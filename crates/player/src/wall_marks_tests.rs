//! Diagnostic (ignored, run by hand on a GPU with ray queries): Paul's
//! plain floor plan walls at High with every ray traced effect on, drawn
//! again with each effect off in turn, as PNGs in
//! `$AXCENITY_MARKS_OUT` (default: the temp folder), and each picture's
//! difference from the first printed.

use axcenity_core::{ClassName, EnumItem, InstanceId, Value, Vector2, Vector3};
use axcenity_render::{
    GraphicsSettings, Quality, RayTracedAmbientOcclusion, RayTracedGlobalIllumination,
    RayTracedReflections, RayTracedShadows, TextureRenderer,
};
use axcenity_scene::Particles;

use super::*;

const WIDTH: u32 = 480;
const HEIGHT: u32 = 270;

fn ray_gpu() -> Option<(axcenity_render::wgpu::Device, axcenity_render::wgpu::Queue)> {
    let instance = axcenity_render::adapters::instance();
    let adapter = pollster::block_on(axcenity_render::adapters::adapter(&instance, None)).ok()?;
    let mut descriptor = axcenity_render::wgpu::DeviceDescriptor::default();
    axcenity_render::adapters::want_ray_tracing(true);
    axcenity_render::adapters::with_ray_queries(&adapter, &mut descriptor);
    pollster::block_on(adapter.request_device(&descriptor)).ok()
}

pub(super) fn wall(
    world: &mut World,
    plan: InstanceId,
    from: (f32, f32),
    to: (f32, f32),
) -> InstanceId {
    let id = world.create(ClassName::PlanWall).unwrap();
    world
        .set_property(id, "Start", Value::Vector2(Vector2::new(from.0, from.1)))
        .unwrap();
    world
        .set_property(id, "End", Value::Vector2(Vector2::new(to.0, to.1)))
        .unwrap();
    world.set_parent(id, Some(plan)).unwrap();
    id
}

pub(super) fn block(world: &mut World, size: Vector3, at: Vector3, color: [f32; 3]) {
    let part = world.create(ClassName::Part).unwrap();
    world.set_parent(part, Some(world.workspace())).unwrap();
    for (name, value) in [
        ("Size", Value::Vector3(size)),
        ("Position", Value::Vector3(at)),
        ("Anchored", Value::Bool(true)),
        (
            "Color",
            Value::Color3(axcenity_core::Color3::new(color[0], color[1], color[2])),
        ),
    ] {
        world.set_property(part, name, value).unwrap();
    }
}

/// A new project's world (the engine's sky, auto exposure), as the
/// editor's Ground template makes it.
/// One set of assets for every world here and its drawing: a floor plan
/// makes its swept trims (a door's casing, mouldings) into models in the
/// assets it's built with, so drawn or cast against another set they were
/// plain boxes, and a door's casing stood over its doorway.
pub(super) fn test_assets() -> Assets {
    static ASSETS: std::sync::OnceLock<Assets> = std::sync::OnceLock::new();
    ASSETS
        .get_or_init(|| Assets::new(std::env::temp_dir()))
        .clone()
}

/// Makes what `world`'s floor plans make, into [`test_assets`]. The
/// generators are kept for the rest of the run: dropped, they take the
/// models they made (the swept trims) back out of the assets.
pub(super) fn generate(world: &mut World) {
    let mut generators = axcenity_procedural::Generators::default();
    generators.update(world, &test_assets());
    std::mem::forget(generators);
}

pub(super) fn template_world() -> World {
    let parent = std::env::temp_dir().join(format!("axcenity-marks-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&parent);
    std::fs::create_dir_all(&parent).unwrap();
    let folder =
        axcenity_project::create_project_from(&parent, "Marks", axcenity_project::Template::Ground)
            .unwrap();
    axcenity_project::load(&folder).unwrap().world
}

/// A yard: three plain floor plan walls (16 across, 24 deep, open at the
/// front, no room) on green ground, with three columns across its open
/// front. Paul's first picture.
fn yard() -> (World, FlyCamera) {
    let mut world = template_world();
    block(
        &mut world,
        Vector3::new(400.0, 1.0, 400.0),
        Vector3::new(0.0, -0.5, 0.0),
        [0.2, 0.35, 0.12],
    );
    let plan = world.create(ClassName::FloorPlan).unwrap();
    world.set_parent(plan, Some(world.workspace())).unwrap();
    wall(&mut world, plan, (-8.0, 12.0), (-8.0, -12.0));
    wall(&mut world, plan, (-8.0, -12.0), (8.0, -12.0));
    wall(&mut world, plan, (8.0, -12.0), (8.0, 12.0));
    for x in [-6.5, 0.0, 6.5] {
        block(
            &mut world,
            Vector3::new(1.2, 10.0, 1.2),
            Vector3::new(x, 5.0, 13.5),
            [0.9, 0.9, 0.9],
        );
    }
    let camera = FlyCamera::looking_at(Vec3::new(-2.0, 5.0, 24.0), Vec3::new(1.0, 4.0, -12.0));
    (world, camera)
}

/// A room: four plain floor plan walls (18 by 12) with a floor and no
/// ceiling (a PlanRoom's defaults), a wide window in the front wall,
/// seen from outside through it with the sun behind. Paul's second.
fn room(ceiling: bool) -> (World, FlyCamera) {
    let mut world = template_world();
    block(
        &mut world,
        Vector3::new(400.0, 1.0, 400.0),
        Vector3::new(0.0, -0.5, 0.0),
        [0.35, 0.37, 0.4],
    );
    let plan = world.create(ClassName::FloorPlan).unwrap();
    world.set_parent(plan, Some(world.workspace())).unwrap();
    let front = wall(&mut world, plan, (-9.0, 6.0), (9.0, 6.0));
    wall(&mut world, plan, (9.0, 6.0), (9.0, -6.0));
    wall(&mut world, plan, (9.0, -6.0), (-9.0, -6.0));
    wall(&mut world, plan, (-9.0, -6.0), (-9.0, 6.0));
    let room = world.create(ClassName::PlanRoom).unwrap();
    world
        .set_property(room, "Point", Value::Vector2(Vector2::new(0.0, 0.0)))
        .unwrap();
    world
        .set_property(room, "Ceiling", Value::Bool(ceiling))
        .unwrap();
    world.set_parent(room, Some(plan)).unwrap();
    let window = world.create(ClassName::PlanOpening).unwrap();
    for (name, value) in [
        ("Wall", Value::Instance(Some(front))),
        (
            "Kind",
            Value::EnumItem(EnumItem {
                enum_name: "PlanOpeningKind".to_owned(),
                item: "Window".to_owned(),
            }),
        ),
        ("Offset", Value::Number(9.0)),
        ("Width", Value::Number(12.0)),
        ("Height", Value::Number(5.0)),
        ("Sill", Value::Number(2.0)),
        ("Glazed", Value::Bool(false)),
    ] {
        world.set_property(window, name, value).unwrap();
    }
    world.set_parent(window, Some(plan)).unwrap();
    let camera = FlyCamera::looking_at(Vec3::new(-1.0, 5.5, 16.0), Vec3::new(0.0, 3.0, -6.0));
    (world, camera)
}

fn window(world: &mut World, plan: InstanceId, wall: InstanceId, at: f32, width: f32) {
    let window = world.create(ClassName::PlanOpening).unwrap();
    for (name, value) in [
        ("Wall", Value::Instance(Some(wall))),
        (
            "Kind",
            Value::EnumItem(EnumItem {
                enum_name: "PlanOpeningKind".to_owned(),
                item: "Window".to_owned(),
            }),
        ),
        ("Offset", Value::Number(at.into())),
        ("Width", Value::Number(width.into())),
        ("Height", Value::Number(3.5)),
        ("Sill", Value::Number(3.0)),
        ("Glazed", Value::Bool(true)),
    ] {
        world.set_property(window, name, value).unwrap();
    }
    world.set_parent(window, Some(plan)).unwrap();
}

/// A closed house (16 by 12, walls 8 tall) with a floor and a gable roof,
/// and `windows` in its front and right walls; the camera inside, at its
/// back. Paul's attic (no windows) and two-window room.
fn house(windows: bool) -> (World, FlyCamera) {
    let mut world = template_world();
    block(
        &mut world,
        Vector3::new(400.0, 1.0, 400.0),
        Vector3::new(0.0, -0.5, 0.0),
        [0.2, 0.35, 0.12],
    );
    let plan = world.create(ClassName::FloorPlan).unwrap();
    world.set_parent(plan, Some(world.workspace())).unwrap();
    world
        .set_property(plan, "WallHeight", Value::Number(8.0))
        .unwrap();
    let front = wall(&mut world, plan, (-8.0, -6.0), (8.0, -6.0));
    let right = wall(&mut world, plan, (8.0, -6.0), (8.0, 6.0));
    wall(&mut world, plan, (8.0, 6.0), (-8.0, 6.0));
    wall(&mut world, plan, (-8.0, 6.0), (-8.0, -6.0));
    let room = world.create(ClassName::PlanRoom).unwrap();
    world
        .set_property(room, "Point", Value::Vector2(Vector2::new(0.0, 0.0)))
        .unwrap();
    world.set_parent(room, Some(plan)).unwrap();
    let roof = world.create(ClassName::PlanRoof).unwrap();
    world
        .set_property(
            roof,
            "Shape",
            Value::EnumItem(EnumItem {
                enum_name: "PlanRoofShape".to_owned(),
                item: "Gable".to_owned(),
            }),
        )
        .unwrap();
    world.set_parent(roof, Some(plan)).unwrap();
    if windows {
        window(&mut world, plan, front, 5.0, 5.0);
        window(&mut world, plan, right, 6.0, 3.0);
    }
    let camera = if windows {
        FlyCamera::looking_at(Vec3::new(-6.0, 4.0, 4.5), Vec3::new(8.0, 3.0, -6.0))
    } else {
        FlyCamera::looking_at(Vec3::new(0.0, 5.0, 5.0), Vec3::new(0.0, 8.0, -6.0))
    };
    (world, camera)
}

/// A small roofless room (four plain walls, 10 by 8, 10 tall, with a
/// wood floor) seen from above outside it, the sun in it. Paul's sixth
/// picture: its shaded back wall drew nearly black, under a wavy line.
fn open_room() -> (World, FlyCamera) {
    let mut world = template_world();
    block(
        &mut world,
        Vector3::new(400.0, 1.0, 400.0),
        Vector3::new(0.0, -0.5, 0.0),
        [0.2, 0.35, 0.12],
    );
    let plan = world.create(ClassName::FloorPlan).unwrap();
    world.set_parent(plan, Some(world.workspace())).unwrap();
    wall(&mut world, plan, (-5.0, -4.0), (5.0, -4.0));
    wall(&mut world, plan, (5.0, -4.0), (5.0, 4.0));
    wall(&mut world, plan, (5.0, 4.0), (-5.0, 4.0));
    wall(&mut world, plan, (-5.0, 4.0), (-5.0, -4.0));
    let room = world.create(ClassName::PlanRoom).unwrap();
    world
        .set_property(room, "Point", Value::Vector2(Vector2::new(0.0, 0.0)))
        .unwrap();
    world.set_parent(room, Some(plan)).unwrap();
    let camera = FlyCamera::looking_at(Vec3::new(-1.0, 15.0, 9.0), Vec3::new(0.5, 3.0, -4.0));
    (world, camera)
}

fn everything_on() -> GraphicsSettings {
    GraphicsSettings {
        ray_tracing: Some(true),
        ray_traced_shadows: Some(RayTracedShadows::High),
        ray_traced_ambient_occlusion: Some(RayTracedAmbientOcclusion::High),
        ray_traced_global_illumination: Some(RayTracedGlobalIllumination::High),
        software_gi_full_quality: Some(true),
        ray_traced_reflections: Some(RayTracedReflections::High),
        ..GraphicsSettings::preset(Quality::High)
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

/// The mean of each channel over the frame.
fn mean(pixels: &[u8]) -> [f32; 3] {
    let mut sum = [0u64; 3];
    for pixel in pixels.chunks_exact(4) {
        for c in 0..3 {
            sum[c] += u64::from(pixel[c]);
        }
    }
    let n = (pixels.len() / 4) as f32;
    sum.map(|s| s as f32 / n)
}

/// How far `b` is from `a`: the mean absolute difference over every
/// channel, and how many pixels moved by more than 8 in any.
fn difference(a: &[u8], b: &[u8]) -> (f32, usize) {
    let mut total = 0u64;
    let mut moved = 0;
    for (x, y) in a.chunks_exact(4).zip(b.chunks_exact(4)) {
        let d: Vec<u32> = (0..3).map(|c| u32::from(x[c].abs_diff(y[c]))).collect();
        total += u64::from(d.iter().sum::<u32>());
        if d.iter().any(|&d| d > 8) {
            moved += 1;
        }
    }
    (total as f32 / (a.len() / 4 * 3) as f32, moved)
}

type Variant = (
    &'static str,
    fn(&mut GraphicsSettings, &mut World, &mut f32),
);
type Scene = (&'static str, fn() -> (World, FlyCamera));

#[test]
#[ignore = "diagnostic: run by hand on a GPU with ray queries"]
fn plain_walls_drawn_with_each_effect_off_in_turn() {
    let Some((device, queue)) = ray_gpu() else {
        eprintln!("skipped: no graphics adapter");
        return;
    };
    let (plain_device, plain_queue) = super::tests::test_gpu().expect("a graphics adapter");
    let out = std::env::var_os("AXCENITY_MARKS_OUT")
        .map(std::path::PathBuf::from)
        .unwrap_or_else(std::env::temp_dir);
    std::fs::create_dir_all(&out).unwrap();
    let variants: [Variant; 12] = [
        ("all", |_, _, _| {}),
        ("no-rt-reflections", |s, _, _| {
            s.ray_traced_reflections = Some(RayTracedReflections::Off)
        }),
        ("no-ssr", |s, _, _| s.screen_space_reflections = Some(false)),
        ("no-rt-ao", |s, _, _| {
            s.ray_traced_ambient_occlusion = Some(RayTracedAmbientOcclusion::Off)
        }),
        ("no-rt-gi", |s, _, _| {
            s.ray_traced_global_illumination = Some(RayTracedGlobalIllumination::Off)
        }),
        ("no-ssgi", |s, _, _| s.screen_space_gi = Some(false)),
        ("no-rt-shadows", |s, _, _| {
            s.ray_traced_shadows = Some(RayTracedShadows::Off)
        }),
        ("no-sky-occlusion", |_, w, _| {
            w.set_property(w.lighting(), "SkyOcclusion", Value::Bool(false))
                .unwrap();
        }),
        // The engine's sky: its air scatters light into every view, the
        // haze between the camera and what it sees.
        ("no-atmosphere", |_, w, _| {
            let lighting = w.lighting();
            let atmospheres: Vec<_> = w
                .get(lighting)
                .unwrap()
                .children()
                .iter()
                .copied()
                .filter(|&id| {
                    w.get(id)
                        .is_some_and(|i| i.class() == ClassName::Atmosphere)
                })
                .collect();
            for id in atmospheres {
                w.destroy(id).unwrap();
            }
        }),
        ("matte-walls", |_, _, r| *r = 0.85),
        // SmoothPlastic, the plain walls' finish until 2026-12-24.
        ("glossy-walls", |_, _, r| *r = 0.2),
        // Drawn on a device opened without ray queries (below): the
        // setting alone is read only when the GPU is opened.
        ("no-ray-tracing", |s, _, _| s.ray_tracing = Some(false)),
    ];
    let scenes: [Scene; 8] = [
        ("open-room", open_room),
        ("closed-room", || {
            let camera =
                FlyCamera::looking_at(Vec3::new(-3.5, 6.0, 3.0), Vec3::new(3.0, 3.0, -3.5));
            (closed_room(), camera)
        }),
        ("yard", yard),
        ("attic", || house(false)),
        ("two-windows", || house(true)),
        ("room", || room(false)),
        ("room-ceiling", || room(true)),
        // The character sample's LowCeiling (Paul's headset check,
        // 2026-12-24): a slab 6 by 8, its underside 3.5 up, open all round.
        ("open-slab", || {
            let mut world = template_world();
            block(
                &mut world,
                Vector3::new(400.0, 1.0, 400.0),
                Vector3::new(0.0, -0.5, 0.0),
                [0.2, 0.35, 0.12],
            );
            block(
                &mut world,
                Vector3::new(6.0, 3.0, 8.0),
                Vector3::new(30.0, 5.0, -10.0),
                [0.8, 0.8, 0.8],
            );
            let camera =
                FlyCamera::looking_at(Vec3::new(27.0, 1.7, -2.0), Vec3::new(30.0, 0.5, -10.0));
            (world, camera)
        }),
    ];
    let assets = test_assets();
    // `AXCENITY_MARKS_ONLY=yard` (or `yard-all`) draws only what starts so.
    let only = std::env::var("AXCENITY_MARKS_ONLY").unwrap_or_default();
    let frames: usize = std::env::var("AXCENITY_MARKS_FRAMES")
        .ok()
        .and_then(|f| f.parse().ok())
        .unwrap_or(180);
    for (scene, make) in scenes {
        let mut first: Option<Vec<u8>> = None;
        for (name, change) in variants {
            if !format!("{scene}-{name}").starts_with(&only) {
                continue;
            }
            let (mut world, camera) = make();
            generate(&mut world);
            let mut settings = everything_on();
            let mut wall_roughness = -1.0;
            change(&mut settings, &mut world, &mut wall_roughness);
            let (device, queue) = if name == "no-ray-tracing" {
                (&plain_device, &plain_queue)
            } else {
                (&device, &queue)
            };
            let mut renderer =
                TextureRenderer::with_graphics(device, queue, (WIDTH, HEIGHT), settings);
            let mut particles = Particles::new();
            let mut pixels = Vec::new();
            for _ in 0..frames {
                let mut list =
                    axcenity_scene::build_draw_list(&world, &assets, camera.to_render_camera());
                if wall_roughness >= 0.0 {
                    for item in &mut list.items {
                        // The plain walls' Plastic.
                        if (item.material.roughness - 0.5).abs() < 1e-3 {
                            item.material.roughness = wall_roughness;
                        }
                    }
                }
                particles.add_weather(&mut list);
                particles.update_against(&world, 1.0 / 60.0, &mut |skip, paths| {
                    axcenity_physics::surface_hits(&world, &assets, skip, paths)
                        .into_iter()
                        .map(|hit| {
                            hit.map(|hit| axcenity_scene::SurfaceHit {
                                position: hit.position,
                                normal: hit.normal,
                                plant: hit.plant,
                                crown: false,
                                part: Some(hit.instance),
                            })
                        })
                        .collect()
                });
                renderer.render(&list).unwrap();
            }
            pixels.extend(renderer.read_pixels());
            save(&out.join(format!("{scene}-{name}.png")), &pixels);
            let against = first.get_or_insert_with(|| pixels.clone());
            let (d, moved) = difference(against, &pixels);
            eprintln!(
                "{scene:>13} {name:>18}: mean {:?}, from all {d:.2} ({moved} px moved)",
                mean(&pixels)
            );
        }
    }
}

/// The light (0 to 255 a channel, summed) of each pixel of a 96-square
/// frame of `world` from `camera` after 48 frames with ray traced GI at
/// `gi` (traced in software: the test GPU has no ray queries), the weather
/// field filled for the sky's light under roofs.
fn lit_pixels(world: &World, camera: &FlyCamera, gi: RayTracedGlobalIllumination) -> Vec<u32> {
    lit_pixels_with_walls(world, camera, gi, None, false)
}

/// How many weather updates fill a room's weather field before a test draws
/// it ([`lit_pixels_with_walls`], [`filled_field`]).
pub(super) const WEATHER_FILLED: usize = 1200;

/// `lit_pixels`, with the plain walls' Plastic (roughness 0.5) drawn at
/// `wall_roughness` when given, and with `leaves` the bright green parts
/// (`LEAF_GREEN`) drawn as leaves letting light through.
fn lit_pixels_with_walls(
    world: &World,
    camera: &FlyCamera,
    gi: RayTracedGlobalIllumination,
    wall_roughness: Option<f32>,
    leaves: bool,
) -> Vec<u32> {
    lit_pixels_with(world, camera, gi, wall_roughness, leaves, None)
}

/// `lit_pixels_with_walls`, with `volume` added to every frame's draw list
/// when given.
fn lit_pixels_with(
    world: &World,
    camera: &FlyCamera,
    gi: RayTracedGlobalIllumination,
    wall_roughness: Option<f32>,
    leaves: bool,
    volume: Option<&axcenity_render::LightProbeVolume>,
) -> Vec<u32> {
    let (device, queue) = super::tests::test_gpu().expect("a graphics adapter");
    let assets = test_assets();
    let settings = GraphicsSettings {
        ray_traced_global_illumination: Some(gi),
        // The level named, in software too (not capped at Medium).
        software_gi_full_quality: Some(true),
        anti_aliasing: Some(axcenity_render::AntiAliasing::Off),
        ..GraphicsSettings::default()
    };
    let mut renderer = TextureRenderer::with_graphics(&device, &queue, (96, 96), settings);
    let mut particles = Particles::new();
    // The weather field filled first, as it is a few seconds into play
    // (in clear weather its roofs are looked under one update in eight):
    // drawn after 48 frames alone, a room's field was still empty, and
    // closed rooms passed with nothing under their roofs known.
    let surfaces = &mut |skip, paths: &[(Vector3, Vector3)]| {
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
    };
    let mut list = axcenity_scene::build_draw_list(world, &assets, camera.to_render_camera());
    for _ in 0..WEATHER_FILLED {
        particles.add_weather(&mut list);
        particles.update_against(world, 1.0 / 60.0, surfaces);
    }
    for _ in 0..48 {
        let mut list = axcenity_scene::build_draw_list(world, &assets, camera.to_render_camera());
        if let Some(roughness) = wall_roughness {
            for item in &mut list.items {
                if (item.material.roughness - 0.5).abs() < 1e-3 {
                    item.material.roughness = roughness;
                }
            }
        }
        if leaves {
            for item in &mut list.items {
                let [r, g, _] = item.material.base_color;
                if g > 0.5 && r < 0.2 {
                    item.material.translucency = 0.42;
                }
            }
        }
        if let Some(volume) = volume {
            list.light_probe_volumes.push(volume.clone());
        }
        particles.add_weather(&mut list);
        particles.update_against(world, 1.0 / 60.0, surfaces);
        // The light bounced round rooms, as the player draws it.
        particles.draw(&mut list, world, &assets);
        renderer.render(&list).unwrap();
    }
    renderer
        .read_pixels()
        .chunks_exact(4)
        .map(|pixel| pixel[..3].iter().map(|&c| u32::from(c)).sum())
        .collect()
}

/// A small roofless room's shaded walls are lit by the open sky over them
/// with ray traced GI on, about as with it off, not left nearly black
/// (Paul, 2026-12-23: a four-walled floor plan room with no roof drew its
/// shaded back wall almost black, under a wavy line). Its walls are
/// thinner than the probes' spacing, so few of the probes around a shaded
/// spot see it, and the light they gave up went nowhere; now it's the
/// sky's where the weather field's roofs say nothing is over it.
#[test]
fn a_small_open_rooms_shade_isnt_black_with_ray_traced_gi() {
    open_room_shade(true);
}

/// The same with Lighting's `SkyOcclusion` off: the roofs ray traced GI
/// asks are kept anyway (until 2026-12-24 they went with it, and the black
/// wedge came back: Paul's ablation audit).
#[test]
fn a_small_open_rooms_shade_isnt_black_with_ray_traced_gi_and_sky_occlusion_off() {
    open_room_shade(false);
}

fn open_room_shade(sky_occlusion: bool) {
    if super::tests::test_gpu().is_none() {
        eprintln!("skipped: no graphics adapter on this machine");
        return;
    }
    let (mut world, _) = open_room();
    world
        .set_property(world.lighting(), "SkyOcclusion", Value::Bool(sky_occlusion))
        .unwrap();
    generate(&mut world);
    let camera = FlyCamera::looking_at(Vec3::new(0.0, 14.0, 5.0), Vec3::new(0.0, 3.0, -4.0));
    let off = lit_pixels(&world, &camera, RayTracedGlobalIllumination::Off);
    let on = lit_pixels(&world, &camera, RayTracedGlobalIllumination::High);
    // The shade: the pixels darker than half the frame's brightest with GI
    // off (the shaded walls and floor), and how bright they are on and off.
    let brightest = *off.iter().max().unwrap();
    let shaded: Vec<usize> = (0..off.len()).filter(|&i| off[i] * 2 < brightest).collect();
    assert!(
        shaded.len() > 300,
        "the room has shade: {} pixels",
        shaded.len()
    );
    let mean = |pixels: &[u32]| {
        shaded.iter().map(|&i| pixels[i] as f32).sum::<f32>() / shaded.len() as f32
    };
    let darkest = |pixels: &[u32]| {
        let mut values: Vec<u32> = shaded.iter().map(|&i| pixels[i]).collect();
        values.sort_unstable();
        values[values.len() / 20] as f32
    };
    let (mean_off, mean_on) = (mean(&off), mean(&on));
    let (dark_off, dark_on) = (darkest(&off), darkest(&on));
    eprintln!(
        "the shade ({} pixels): mean {mean_on} with GI on against {mean_off} off; darkest 5% {dark_on} against {dark_off}",
        shaded.len()
    );
    assert!(
        mean_on > mean_off * 0.85,
        "lit by the sky: {mean_on} against {mean_off}"
    );
    assert!(
        dark_on > dark_off * 0.75,
        "no black patches: {dark_on} against {dark_off}"
    );
}

/// `open_room` closed: a ceiling on its walls and no openings, at a fixed
/// exposure so how dark it is inside can be compared.
fn closed_room() -> World {
    let (mut world, _) = open_room();
    let room = world
        .descendants(world.workspace())
        .into_iter()
        .find(|&id| {
            world
                .get(id)
                .is_some_and(|i| i.class() == ClassName::PlanRoom)
        })
        .unwrap();
    world
        .set_property(room, "Ceiling", Value::Bool(true))
        .unwrap();
    world
        .set_property(world.lighting(), "AutoExposure", Value::Bool(false))
        .unwrap();
    generate(&mut world);
    world
}

/// A closed room (no window, no door, a ceiling) in the sunlit yard is
/// dark inside, with ray traced GI on and off: no light gets in through
/// its walls or ceiling, and GI makes it no brighter. Paul, 2026-12-24:
/// "test it in a closed room to make sure there is no bleed", and then his
/// audit: with GI off it glowed sky blue (a flat 15% of the sky under any
/// roof, and a stripe down each corner where the field's sky rays started
/// inside the walls), and with GI on its probes took the sky's light from
/// the walls their rays hit.
#[test]
fn a_closed_room_takes_no_light_through_its_walls_with_ray_traced_gi() {
    if super::tests::test_gpu().is_none() {
        eprintln!("skipped: no graphics adapter on this machine");
        return;
    }
    let world = closed_room();
    let camera = FlyCamera::looking_at(Vec3::new(-3.5, 6.0, 3.0), Vec3::new(3.0, 3.0, -3.5));
    let off = lit_pixels(&world, &camera, RayTracedGlobalIllumination::Off);
    let on = lit_pixels(&world, &camera, RayTracedGlobalIllumination::High);
    let mean = |pixels: &[u32]| pixels.iter().sum::<u32>() as f32 / pixels.len() as f32;
    let brightest = |pixels: &[u32]| *pixels.iter().max().unwrap();
    eprintln!(
        "inside the closed room: mean {} with GI on against {} off; brightest {} against {}",
        mean(&on),
        mean(&off),
        brightest(&on),
        brightest(&off)
    );
    // Values are the sum of a pixel's three channels (0 to 765). In the
    // software GI path this is 0 on and off (2026-12-24; before the
    // audit's fixes 64 on against 68 off, brightest 119 against 131); the
    // open room's shade is about 220.
    for (gi, pixels) in [("on", &on), ("off", &off)] {
        assert!(
            mean(pixels) < 30.0 && brightest(pixels) < 60,
            "the closed room isn't dark with GI {gi}: mean {}, brightest {}",
            mean(pixels),
            brightest(pixels)
        );
    }
    assert!(
        mean(&on) <= mean(&off) * 1.1 + 2.0,
        "GI brightened the closed room: mean {} against {} off",
        mean(&on),
        mean(&off)
    );
    assert!(
        brightest(&on) as f32 <= brightest(&off) as f32 * 1.15 + 4.0,
        "a spot in the closed room is lit through its walls: {} against {} off",
        brightest(&on),
        brightest(&off)
    );
}

/// The closed room stays dark with glossy walls, and with Lighting's
/// `SkyOcclusion` off (Paul's ablation matrix on the PC, 2026-12-24: a
/// smooth wall's reflection took the whole sky, mean 2 of 255 with a blue
/// tint, and with `SkyOcclusion` off the air's haze lit the room, 8 of
/// 255). GI on, as in the matrix.
#[test]
fn a_closed_room_stays_dark_with_glossy_walls_or_sky_occlusion_off() {
    if super::tests::test_gpu().is_none() {
        eprintln!("skipped: no graphics adapter on this machine");
        return;
    }
    let camera = FlyCamera::looking_at(Vec3::new(-3.5, 6.0, 3.0), Vec3::new(3.0, 3.0, -3.5));
    let mut world = closed_room();
    let glossy = lit_pixels_with_walls(
        &world,
        &camera,
        RayTracedGlobalIllumination::High,
        Some(0.2),
        false,
    );
    world
        .set_property(world.lighting(), "SkyOcclusion", Value::Bool(false))
        .unwrap();
    let unoccluded = lit_pixels(&world, &camera, RayTracedGlobalIllumination::High);
    let mean = |pixels: &[u32]| pixels.iter().sum::<u32>() as f32 / pixels.len() as f32;
    for (what, pixels) in [
        ("glossy walls", &glossy),
        ("sky occlusion off", &unoccluded),
    ] {
        let brightest = *pixels.iter().max().unwrap();
        eprintln!("{what}: mean {}, brightest {brightest}", mean(pixels));
        assert!(
            mean(pixels) < 3.0 && brightest < 30,
            "the closed room isn't dark with {what}: mean {}, brightest {brightest}",
            mean(pixels)
        );
    }
}

/// A bright green part, drawn as a leaf by `lit_pixels_with_walls`.
const LEAF_GREEN: [f32; 3] = [0.1, 0.9, 0.1];

/// A leafy plant on a closed room's floor is as dark as the room, with ray
/// traced GI on and off (Paul, 2026-12-25, a house in Overgrown Street:
/// "the leaves are vibrant again", ivy and plants glowing green in a dark
/// room). The light a leaf lets through from behind took the whole sky's
/// light under any roof.
#[test]
fn a_leaf_in_a_closed_room_is_as_dark_as_the_room() {
    if super::tests::test_gpu().is_none() {
        eprintln!("skipped: no graphics adapter on this machine");
        return;
    }
    let mut world = closed_room();
    block(
        &mut world,
        Vector3::new(2.5, 1.5, 2.5),
        Vector3::new(1.5, 0.75, -1.5),
        LEAF_GREEN,
    );
    let camera = FlyCamera::looking_at(Vec3::new(-3.5, 6.0, 3.0), Vec3::new(3.0, 3.0, -3.5));
    let mean = |pixels: &[u32]| pixels.iter().sum::<u32>() as f32 / pixels.len() as f32;
    for gi in [
        RayTracedGlobalIllumination::Off,
        RayTracedGlobalIllumination::High,
    ] {
        let pixels = lit_pixels_with_walls(&world, &camera, gi, None, true);
        let brightest = *pixels.iter().max().unwrap();
        eprintln!(
            "a leaf in the closed room, GI {gi:?}: mean {}, brightest {brightest}",
            mean(&pixels)
        );
        // With GI on a few of the leaf's pixels take a trace (35 of 765):
        // the light through a leaf skips the probes' visibility, for its
        // cost (`surrounding_diffuse_unseen`).
        assert!(
            mean(&pixels) < 3.0 && brightest < 60,
            "the leaf glows in the closed room with GI {gi:?}: mean {}, brightest {brightest}",
            mean(&pixels)
        );
    }
}

/// `closed_room` with an open window 4 wide and 6 high, 1 over the floor,
/// in its front wall.
fn room_with_an_opening() -> World {
    room_with_a_window(1.0, 6.0)
}

/// [`closed_room`] with an unglazed window 4 wide in its front wall (-Z),
/// `sill` over the floor and `height` tall.
fn room_with_a_window(sill: f64, height: f64) -> World {
    let mut world = closed_room();
    let front = world
        .descendants(world.workspace())
        .into_iter()
        .find(|&id| {
            world.get(id).is_some_and(|i| {
                i.class() == ClassName::PlanWall
                    && i.property("Start") == Some(&Value::Vector2(Vector2::new(-5.0, -4.0)))
            })
        })
        .unwrap();
    let plan = world.get(front).unwrap().parent().unwrap();
    let opening = world.create(ClassName::PlanOpening).unwrap();
    for (name, value) in [
        ("Wall", Value::Instance(Some(front))),
        (
            "Kind",
            Value::EnumItem(EnumItem {
                enum_name: "PlanOpeningKind".to_owned(),
                item: "Window".to_owned(),
            }),
        ),
        ("Offset", Value::Number(5.0)),
        ("Width", Value::Number(4.0)),
        ("Height", Value::Number(height)),
        ("Sill", Value::Number(sill)),
        ("Glazed", Value::Bool(false)),
    ] {
        world.set_property(opening, name, value).unwrap();
    }
    world.set_parent(opening, Some(plan)).unwrap();
    generate(&mut world);
    world
}

/// The weather field round `world`'s room once it's filled
/// ([`WEATHER_FILLED`] frames, the camera inside), as the player makes it.
fn filled_field(world: &World) -> std::sync::Arc<axcenity_render::WeatherField> {
    let assets = test_assets();
    let camera = FlyCamera::looking_at(Vec3::new(0.0, 5.0, -3.0), Vec3::new(0.0, 1.0, 3.5));
    let mut particles = Particles::new();
    let mut field = None;
    for _ in 0..WEATHER_FILLED {
        let mut list = axcenity_scene::build_draw_list(world, &assets, camera.to_render_camera());
        particles.add_weather(&mut list);
        field = list.weather_field.clone();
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
    let field = field.expect("a weather field");
    for z in -6..=6 {
        let row: Vec<String> = (-7..=7)
            .map(|x| {
                format!(
                    "{:4.0}",
                    sky_share_at(&field, x as f32 + 0.5, z as f32 + 0.5) * 100.0
                )
            })
            .collect();
        eprintln!("sky % z {z:3}: {}", row.join(""));
    }
    field
}

/// The share of the sky's light the field gives the floor at `(x, z)`
/// under a roof (channel 2 over the prints: 2 a level, the square root in
/// 15 levels); 1 in the open.
fn sky_share_at(field: &axcenity_render::WeatherField, x: f32, z: f32) -> f32 {
    let gx = ((x - field.origin[0]) / field.cell_size).floor() as usize;
    let gz = ((z - field.origin[1]) / field.cell_size).floor() as usize;
    let cell = field.cells[gz * field.size as usize + gx];
    if cell[1] < -0.5 {
        0.0
    } else if cell[1] > 0.5 || cell[0] < -1.0e8 {
        1.0
    } else {
        // The floor's code: the first 4 bits (the sides' are over them).
        (((cell[2] / 2.0).floor() % 16.0) / 15.0).powi(2)
    }
}

/// The weather field carries daylight in through a room's window to the
/// back of the room, with no light placed, by the time it's filled: what
/// lights the room's floor and walls with ray traced GI off (Paul,
/// 2026-12-25: a house with two windows and an open door drew a black
/// floor and ceiling).
#[test]
fn a_room_with_an_openings_field_carries_daylight_in() {
    let world = room_with_an_opening();
    let field = filled_field(&world);
    // The window is in the front wall (z -4), from x -2 to 2, with glass.
    let by_window = sky_share_at(&field, 0.5, -2.5);
    let back = sky_share_at(&field, 0.5, 2.5);
    assert!(by_window > 0.1, "by the window: {by_window}");
    assert!(back > 0.01, "at the back: {back}");
    assert!(
        by_window > back * 3.0,
        "{by_window} by the window against {back}"
    );
}

/// A closed room's field lets no daylight in anywhere on its floor, along
/// its walls and in its corners too, once filled.
#[test]
fn a_closed_rooms_field_lets_no_daylight_in() {
    let field = filled_field(&closed_room());
    for z in -4..=3 {
        for x in -5..=4 {
            let share = sky_share_at(&field, x as f32 + 0.5, z as f32 + 0.5);
            assert!(
                share == 0.0,
                "the floor at ({x}, {z}) takes {share} of the sky"
            );
        }
    }
}

/// The closed room with an opening in its front wall, a window with no
/// glass from 1 to 7 up and 4 across: daylight comes in through it and is
/// carried on round the room, so with ray traced GI off its floor and back
/// walls aren't black, and no brighter than with GI on (Paul, 2026-12-25:
/// in a house in Overgrown Street with two windows and an open door the
/// floor and ceiling were black at High, where GI is off). Measured in the
/// cloud 2026-12-25: mean 13.6 and darkest tenth 7 with GI off (0 and 0
/// before the fill), 38.6 and 27 with it on. The fill carries the sky's
/// light only, about the daylight factor a real room has (2 to 4% at the
/// back); GI on also bounces the sun's patch on the floor round the room.
#[test]
fn a_room_with_an_opening_is_lit_round_it_with_ray_traced_gi_off() {
    if super::tests::test_gpu().is_none() {
        eprintln!("skipped: no graphics adapter on this machine");
        return;
    }
    let world = room_with_an_opening();
    // From inside by the opening, looking at the back of the room.
    let camera = FlyCamera::looking_at(Vec3::new(0.0, 5.0, -3.0), Vec3::new(0.0, 1.0, 3.5));
    let off = lit_pixels(&world, &camera, RayTracedGlobalIllumination::Off);
    let on = lit_pixels(&world, &camera, RayTracedGlobalIllumination::High);
    let mean = |pixels: &[u32]| pixels.iter().sum::<u32>() as f32 / pixels.len() as f32;
    let darkest = |pixels: &[u32]| {
        let mut values = pixels.to_vec();
        values.sort_unstable();
        values[values.len() / 10] as f32
    };
    eprintln!(
        "the room's back, lit through its opening: mean {} with GI off against {} on; darkest tenth {} against {}",
        mean(&off),
        mean(&on),
        darkest(&off),
        darkest(&on)
    );
    assert!(
        mean(&off) > 8.0,
        "the room is dark with GI off: mean {}",
        mean(&off)
    );
    assert!(
        darkest(&off) > 4.0,
        "the room is black away from its opening with GI off: darkest tenth {}",
        darkest(&off)
    );
    assert!(
        mean(&off) <= mean(&on) * 1.15 + 6.0,
        "GI off is brighter than GI on: {} against {}",
        mean(&off),
        mean(&on)
    );
}

/// A street's light probe volume, as Overgrown Street's: a box over the
/// room with an opening and the yard round it, probes every 4 units or
/// so, each lit as a bake would light it: the open yard's daylight where
/// it stands outside the room, next to nothing inside it; or, with
/// `inside_left_out`, those inside it left out (as if baked in a solid), so
/// only probes outside its walls stand round it.
fn street_volume(inside_left_out: bool) -> axcenity_render::LightProbeVolume {
    street_volume_at(inside_left_out, 0.0)
}

/// [`street_volume`] moved `shift` along X: by 1.5 a column of the
/// street's bright probes stands in the cell of the room's east wall
/// (x 5.5), as one stood in HouseFarWest's back wall.
fn street_volume_at(inside_left_out: bool, shift: f32) -> axcenity_render::LightProbeVolume {
    let center = Vec3::new(shift, 5.0, 0.0);
    let half_size = Vec3::new(14.0, 5.0, 12.0);
    let counts = [7u32, 3, 6];
    // X first, then Y, then Z, as the grid keeps them.
    let mut probes = Vec::new();
    let mut invalid = Vec::new();
    for z in 0..counts[2] {
        for y in 0..counts[1] {
            for x in 0..counts[0] {
                let cell = Vec3::new(x as f32, y as f32, z as f32);
                let size = Vec3::new(counts[0] as f32, counts[1] as f32, counts[2] as f32);
                let at = center + ((cell + 0.5) / size - 0.5) * 2.0 * half_size;
                let inside = at.x.abs() < 5.0 && at.z.abs() < 4.0 && at.y < 8.0;
                let light = if inside { [0.02; 3] } else { [1.6, 1.7, 1.9] };
                if inside && inside_left_out {
                    invalid.push(probes.len() as u32);
                }
                probes.push([light, [0.0; 3], [0.0; 3], [0.0; 3]]);
            }
        }
    }
    axcenity_render::LightProbeVolume {
        center,
        rotation: axcenity_render::glam::Quat::IDENTITY,
        half_size,
        blend_distance: 1.0,
        probes: axcenity_render::LightProbeGrid {
            key: 7,
            counts,
            probes: std::sync::Arc::new(probes),
            invalid: std::sync::Arc::new(invalid),
            sky: None,
        },
    }
}

/// The room with an opening inside a street's baked light probe volume
/// isn't lit as the street, with ray traced GI off: probes standing in the
/// open yard round it don't light it as the yard (Paul's Overgrown Street,
/// PC walk into a house 2026-12-25: the room's far end read 14.1 with the
/// street's volume, 2.4 without it and 2.9 with ray traced GI). The field
/// says which probes stand where the room does (`probe_agrees`). With only
/// probes outside its walls round it, the room is lit as without the
/// volume, by the daylight the field carries in; with the dark ones inside
/// it too, by those. Cloud, 2026-12-25: 141 with the volume against 45
/// without before.
#[test]
fn a_room_inside_a_streets_probe_volume_isnt_lit_as_the_street() {
    if super::tests::test_gpu().is_none() {
        eprintln!("skipped: no graphics adapter on this machine");
        return;
    }
    let world = room_with_an_opening();
    let camera = FlyCamera::looking_at(Vec3::new(0.0, 5.0, -3.0), Vec3::new(0.0, 1.0, 3.5));
    let gi = RayTracedGlobalIllumination::Off;
    let mean = |pixels: &[u32]| pixels.iter().sum::<u32>() as f32 / pixels.len() as f32;
    let without = mean(&lit_pixels_with(&world, &camera, gi, None, false, None));
    let outside_only = street_volume(true);
    let only_outside = mean(&lit_pixels_with(
        &world,
        &camera,
        gi,
        None,
        false,
        Some(&outside_only),
    ));
    let whole = street_volume(false);
    let with = mean(&lit_pixels_with(
        &world,
        &camera,
        gi,
        None,
        false,
        Some(&whole),
    ));
    let in_its_wall = mean(&lit_pixels_with(
        &world,
        &camera,
        gi,
        None,
        false,
        Some(&street_volume_at(true, 1.5)),
    ));
    eprintln!(
        "the room's back inside a street's probe volume: mean {with} with its probes inside \
         and out, {only_outside} with only those outside its walls, {in_its_wall} with street \
         probes in its east wall's cells, {without} without it"
    );
    assert!(
        with <= without * 1.5 + 6.0,
        "the street's probes light the room: {with} against {without}"
    );
    assert!(
        (only_outside - without).abs() <= without * 0.3 + 6.0,
        "probes outside its walls change the room: {only_outside} against {without}"
    );
    assert!(
        (in_its_wall - without).abs() <= without * 0.3 + 6.0,
        "street probes in its wall's cells light the room: {in_its_wall} against {without}"
    );
}

/// Under a closed house's gable roof, the attic room with no openings is
/// dark with ray traced GI on and off (Paul's ablation audit, 2026-12-24:
/// with GI off it glowed sky blue).
#[test]
fn a_closed_attic_is_dark_with_ray_traced_gi_on_and_off() {
    if super::tests::test_gpu().is_none() {
        eprintln!("skipped: no graphics adapter on this machine");
        return;
    }
    let (mut world, camera) = house(false);
    generate(&mut world);
    let off = lit_pixels(&world, &camera, RayTracedGlobalIllumination::Off);
    let on = lit_pixels(&world, &camera, RayTracedGlobalIllumination::High);
    let mean = |pixels: &[u32]| pixels.iter().sum::<u32>() as f32 / pixels.len() as f32;
    eprintln!(
        "inside the attic: mean {} with GI on against {} off",
        mean(&on),
        mean(&off)
    );
    for (gi, pixels) in [("on", &on), ("off", &off)] {
        assert!(
            mean(pixels) < 30.0,
            "the attic isn't dark with GI {gi}: mean {}",
            mean(pixels)
        );
    }
}

/// A room with two windows is lit by what comes in through them, and with
/// ray traced GI off it's no brighter than with it on: GI adds the light
/// that comes in a window and bounces round the room, and with it off only
/// the room's bounce (`Lighting.RoomBounce`, matched to GI's) stands in
/// for it (Paul's ablation audit, 2026-12-24: with GI off it was brighter
/// everywhere, a flat 15% of the sky under any roof). Both are drawn at one
/// exposure: a test's clock doesn't move, so auto exposure keeps its first
/// metering, and with GI on that's before its probes are traced, when the
/// room's bounce fills in for them (2026-12-30: the GI picture was drawn
/// half a stop darker for it). Runs out of memory in some cloud
/// containers' software renderer; run it on a desktop GPU if so.
#[test]
fn a_two_window_room_is_no_brighter_with_ray_traced_gi_off() {
    if super::tests::test_gpu().is_none() {
        eprintln!("skipped: no graphics adapter on this machine");
        return;
    }
    let (mut world, camera) = house(true);
    let lighting = world.lighting();
    world
        .set_property(lighting, "AutoExposure", Value::Bool(false))
        .unwrap();
    world
        .set_property(lighting, "Exposure", Value::Number(12.0))
        .unwrap();
    generate(&mut world);
    let off = lit_pixels(&world, &camera, RayTracedGlobalIllumination::Off);
    let on = lit_pixels(&world, &camera, RayTracedGlobalIllumination::High);
    let mean = |pixels: &[u32]| pixels.iter().sum::<u32>() as f32 / pixels.len() as f32;
    eprintln!(
        "inside the two-window room: mean {} with GI on against {} off",
        mean(&on),
        mean(&off)
    );
    assert!(
        mean(&off) <= mean(&on) * 1.05 + 2.0,
        "brighter with GI off: {} against {} on",
        mean(&off),
        mean(&on)
    );
    assert!(
        mean(&on) > 20.0,
        "lit through its windows: mean {}",
        mean(&on)
    );
}

/// A new project's ground with one small floor plan house, 10 by 8, with a
/// door and a window in its front and back walls and a gable roof, and a
/// person-sized block by each of those walls (Paul's 2026-12-25 pictures).
fn small_house() -> World {
    let mut world = template_world();
    let plan = world.create(ClassName::FloorPlan).unwrap();
    world.set_parent(plan, Some(world.workspace())).unwrap();
    let front = wall(&mut world, plan, (-5.0, -4.0), (5.0, -4.0));
    wall(&mut world, plan, (5.0, -4.0), (5.0, 4.0));
    let back = wall(&mut world, plan, (5.0, 4.0), (-5.0, 4.0));
    wall(&mut world, plan, (-5.0, 4.0), (-5.0, -4.0));
    let room = world.create(ClassName::PlanRoom).unwrap();
    world
        .set_property(room, "Point", Value::Vector2(Vector2::new(0.0, 0.0)))
        .unwrap();
    world.set_parent(room, Some(plan)).unwrap();
    let roof = world.create(ClassName::PlanRoof).unwrap();
    world
        .set_property(
            roof,
            "Shape",
            Value::EnumItem(EnumItem {
                enum_name: "PlanRoofShape".to_owned(),
                item: "Gable".to_owned(),
            }),
        )
        .unwrap();
    world.set_parent(roof, Some(plan)).unwrap();
    for wall in [front, back] {
        window(&mut world, plan, wall, 6.5, 3.0);
        let door = world.create(ClassName::PlanOpening).unwrap();
        for (name, value) in [
            ("Wall", Value::Instance(Some(wall))),
            (
                "Kind",
                Value::EnumItem(EnumItem {
                    enum_name: "PlanOpeningKind".to_owned(),
                    item: "Door".to_owned(),
                }),
            ),
            ("Offset", Value::Number(2.5)),
        ] {
            world.set_property(door, name, value).unwrap();
        }
        world.set_parent(door, Some(plan)).unwrap();
    }
    // A person by each long wall.
    block(
        &mut world,
        Vector3::new(1.2, 5.6, 0.8),
        Vector3::new(2.5, 2.8, -6.0),
        [0.2, 0.25, 0.5],
    );
    block(
        &mut world,
        Vector3::new(1.2, 5.6, 0.8),
        Vector3::new(2.5, 2.8, 6.0),
        [0.2, 0.25, 0.5],
    );
    figure(&mut world, Vector3::new(-9.0, 0.0, 0.0));
    generate(&mut world);
    world
}

/// A character standing with its feet at `feet`, out of blocks as a
/// character's body is (two legs, a torso, a head) in a Model with a
/// Humanoid, so the weather passes it by as it does one in Play.
fn figure(world: &mut World, feet: Vector3) {
    let model = world.create(ClassName::Model).unwrap();
    world.set_parent(model, Some(world.workspace())).unwrap();
    let humanoid = world.create(ClassName::Humanoid).unwrap();
    world.set_parent(humanoid, Some(model)).unwrap();
    let pieces = [
        (Vector3::new(0.35, 1.9, 0.4), Vector3::new(-0.22, 0.95, 0.0)),
        (Vector3::new(0.35, 1.9, 0.4), Vector3::new(0.22, 0.95, 0.0)),
        (Vector3::new(0.9, 1.6, 0.5), Vector3::new(0.0, 2.7, 0.0)),
        (Vector3::new(0.5, 0.6, 0.5), Vector3::new(0.0, 3.85, 0.0)),
    ];
    for (size, at) in pieces {
        let part = world.create(ClassName::Part).unwrap();
        world.set_parent(part, Some(model)).unwrap();
        for (name, value) in [
            ("Size", Value::Vector3(size)),
            (
                "Position",
                Value::Vector3(Vector3::new(feet.x + at.x, feet.y + at.y, feet.z + at.z)),
            ),
            ("Anchored", Value::Bool(true)),
            (
                "Color",
                Value::Color3(axcenity_core::Color3::new(0.6, 0.45, 0.35)),
            ),
        ] {
            world.set_property(part, name, value).unwrap();
        }
    }
}

/// Diagnostic (ignored): the small house's weather field filled as in
/// Play, printed round the front wall: each cell's roof height, `S` for a
/// solid cell, and the sky's share under its roof in percent.
#[test]
#[ignore = "diagnostic: run by hand"]
fn a_small_houses_field_round_its_walls() {
    let world = small_house();
    let assets = test_assets();
    let camera = FlyCamera::looking_at(Vec3::new(-1.0, 4.0, -11.0), Vec3::new(1.0, 3.0, -4.0));
    let mut particles = Particles::new();
    let mut list = axcenity_scene::build_draw_list(&world, &assets, camera.to_render_camera());
    for _ in 0..WEATHER_FILLED {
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
    }
    let mut list = axcenity_scene::build_draw_list(&world, &assets, camera.to_render_camera());
    particles.add_weather(&mut list);
    let field = list.weather_field.expect("a weather field");
    eprintln!("origin {:?} cell {}", field.origin, field.cell_size);
    for z in -9..=6 {
        let mut row = format!("z {z:3}:");
        for x in -8..=8 {
            let gx = ((x as f32 + 0.5 - field.origin[0]) / field.cell_size).floor() as usize;
            let gz = ((z as f32 + 0.5 - field.origin[1]) / field.cell_size).floor() as usize;
            let c = field.cells[gz * field.size as usize + gx];
            let sky = ((c[2] / 2.0).floor() % 16.0 / 15.0).powi(2);
            let solid = (c[3] / 1_048_576.0).floor() >= 15.0;
            row += &if c[1] < -0.5 || solid {
                "      S".to_owned()
            } else if c[0] <= -1.0e8 {
                "      .".to_owned()
            } else {
                format!(" {:3.0}/{:2.0}", c[0], sky * 100.0)
            };
        }
        eprintln!("{row}");
    }
    // Along the front wall: each cell's sky toward +X, -X, +Z and -Z in
    // percent (the sides' codes, 3 bits each over the share up).
    for z in -6..=-3 {
        let mut row = format!("sides z {z:3}:");
        for x in -6..=5 {
            let gx = ((x as f32 + 0.5 - field.origin[0]) / field.cell_size).floor() as usize;
            let gz = ((z as f32 + 0.5 - field.origin[1]) / field.cell_size).floor() as usize;
            let c = field.cells[gz * field.size as usize + gx];
            let sides = ((c[2] / 2.0).floor() / 16.0).floor() as u32;
            let side: Vec<String> = (0..4)
                .map(|k| format!("{:.0}", ((sides >> (3 * k)) & 7) as f32 / 7.0 * 100.0))
                .collect();
            row += &format!(" {}", side.join("/"));
        }
        eprintln!("{row}");
    }
}

/// Diagnostic (ignored): a new project's ground with one small floor plan
/// house (a door, a window, a gable roof) and a person-sized block by its
/// wall, as Paul's 2026-12-25 pictures, the weather field filled as in
/// Play; drawn at High without ray tracing from near and far, again with
/// each darkening effect off in turn, as PNGs in `$AXCENITY_AUDIT_OUT`.
#[test]
#[ignore = "diagnostic: run by hand"]
fn a_small_house_outside_with_each_darkening_off() {
    let Some((device, queue)) = super::tests::test_gpu() else {
        return;
    };
    let out = std::env::var_os("AXCENITY_AUDIT_OUT")
        .map(std::path::PathBuf::from)
        .unwrap_or_else(std::env::temp_dir);
    std::fs::create_dir_all(&out).unwrap();
    let world = small_house();
    let assets = test_assets();
    let views = [
        (
            "front-far",
            Vec3::new(-6.0, 6.0, -22.0),
            Vec3::new(1.0, 3.0, -4.0),
        ),
        (
            "front-near",
            Vec3::new(-1.0, 4.0, -11.0),
            Vec3::new(1.0, 3.0, -4.0),
        ),
        (
            "back-far",
            Vec3::new(6.0, 6.0, 22.0),
            Vec3::new(-1.0, 3.0, 4.0),
        ),
        (
            "back-near",
            Vec3::new(1.0, 4.0, 11.0),
            Vec3::new(-1.0, 3.0, 4.0),
        ),
        (
            "front-sill",
            Vec3::new(0.5, 3.8, -6.5),
            Vec3::new(1.5, 3.0, -4.0),
        ),
        (
            "back-sill",
            Vec3::new(-0.5, 3.8, 6.5),
            Vec3::new(-1.5, 3.0, 4.0),
        ),
        (
            "feet",
            Vec3::new(-12.0, 2.5, -3.0),
            Vec3::new(-9.0, 0.5, 0.0),
        ),
    ];
    let variants: [Variant; 18] = [
        ("all", |_, _, _| {}),
        ("no-post", |s, _, _| s.post_processing = Some(false)),
        ("no-reflections", |s, _, _| {
            s.reflection_quality = Some(axcenity_render::ReflectionQuality::Low)
        }),
        ("illuminance", |_, _, _| {}),
        ("normals", |_, _, _| {}),
        ("occlusion", |_, _, _| {}),
        ("unlit", |_, _, _| {}),
        ("no-realtime-gi", |s, _, _| s.realtime_gi = Some(false)),
        ("no-ssgi", |s, _, _| s.screen_space_gi = Some(false)),
        ("no-ssr", |s, _, _| s.screen_space_reflections = Some(false)),
        ("no-camera-probe", |s, _, _| {
            s.camera_reflection_probe = Some(false)
        }),
        ("no-sun-shadows", |_, w, _| {
            w.set_property(w.lighting(), "ShadowsEnabled", Value::Bool(false))
                .unwrap();
        }),
        ("no-sky-occlusion", |_, w, _| {
            w.set_property(w.lighting(), "SkyOcclusion", Value::Bool(false))
                .unwrap();
        }),
        ("no-ao", |s, _, _| {
            s.ambient_occlusion = Some(axcenity_render::AmbientOcclusion::Off)
        }),
        ("no-contact", |s, _, _| s.contact_shadows = Some(false)),
        ("no-field", |_, _, _| {}),
        // Everything ray traced, where the graphics card can.
        ("ray-traced", |s, _, _| *s = everything_on()),
        // The Medium preset draws with FXAA: no TAA, so the shadows' samples
        // stand still.
        ("medium", |s, _, _| {
            *s = GraphicsSettings::preset(Quality::Medium);
            s.ray_tracing = Some(false);
        }),
    ];
    // A comma-separated list of view-variant names, or their starts.
    let only = std::env::var("AXCENITY_AUDIT_ONLY").unwrap_or_default();
    let only: Vec<&str> = only.split(',').collect();
    let surfaces = &mut |world: &World, skip, paths: &[(Vector3, Vector3)]| {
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
    };
    for (view, eye, at) in views {
        if !only
            .iter()
            .any(|only| view.starts_with(only) || only.starts_with(view))
        {
            continue;
        }
        let camera = FlyCamera::looking_at(eye, at);
        let mut particles = Particles::new();
        let mut list = axcenity_scene::build_draw_list(&world, &assets, camera.to_render_camera());
        for _ in 0..WEATHER_FILLED {
            particles.add_weather(&mut list);
            particles.update_against(&world, 1.0 / 60.0, &mut |skip, paths| {
                surfaces(&world, skip, paths)
            });
        }
        for (name, change) in variants {
            if !only
                .iter()
                .any(|only| format!("{view}-{name}").starts_with(only))
            {
                continue;
            }
            let mut world = world.clone();
            let mut settings = GraphicsSettings::preset(Quality::High);
            settings.ray_tracing = Some(false);
            let mut unused = 0.0;
            change(&mut settings, &mut world, &mut unused);
            let mut renderer =
                TextureRenderer::with_graphics(&device, &queue, (WIDTH, HEIGHT), settings);
            renderer.set_debug_view(match name {
                "illuminance" => Some(axcenity_render::DebugView::Illuminance),
                "normals" => Some(axcenity_render::DebugView::Normals),
                "occlusion" => Some(axcenity_render::DebugView::AmbientOcclusion),
                "unlit" => Some(axcenity_render::DebugView::Unlit),
                _ => None,
            });
            for _ in 0..24 {
                let mut list =
                    axcenity_scene::build_draw_list(&world, &assets, camera.to_render_camera());
                particles.add_weather(&mut list);
                if name == "no-field" {
                    list.weather_field = None;
                }
                renderer.render(&list).unwrap();
            }
            let pixels = renderer.read_pixels();
            save(&out.join(format!("{view}-{name}.png")), &pixels);
            eprintln!("{view:>11} {name:>17}: mean {:?}", mean(&pixels));
        }
    }
}

/// The same point of a shaded wall draws as bright seen from 3 units as
/// from 40, with exposure held (Paul, 2026-12-25: "The lighting in this
/// shot magically changes when I get close to it"; the wall went grey to
/// dark green as the camera came near). The small house's front wall, in
/// the shade under its eave, below its window, from straight out.
#[test]
fn a_shaded_wall_keeps_its_brightness_from_near_to_far() {
    let Some((device, queue)) = super::tests::test_gpu() else {
        return;
    };
    let mut world = small_house();
    world
        .set_property(world.lighting(), "AutoExposure", Value::Bool(false))
        .unwrap();
    let assets = test_assets();
    // Drawn without ray tracing, and with all of it on (its GI traced in
    // software where the graphics card has no ray queries).
    let mut plain = GraphicsSettings::preset(Quality::High);
    plain.ray_tracing = Some(false);
    let point = Vec3::new(-2.0, 1.5, -4.0);
    let distances = [3.0, 6.0, 12.0, 24.0, 40.0];
    // The weather field filled from each place first, then each renderer
    // in turn: two at once ran the cloud's software GPU out of memory.
    let lists: Vec<_> = distances
        .iter()
        .map(|&distance| {
            let camera = FlyCamera::looking_at(point - Vec3::Z * distance, point);
            let mut particles = Particles::new();
            let mut list =
                axcenity_scene::build_draw_list(&world, &assets, camera.to_render_camera());
            for _ in 0..WEATHER_FILLED {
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
            }
            particles.add_weather(&mut list);
            list
        })
        .collect();
    let mut seen = [Vec::new(), Vec::new()];
    for (settings, seen) in [plain, everything_on()].into_iter().zip(&mut seen) {
        let mut renderer = TextureRenderer::with_graphics(&device, &queue, (96, 96), settings);
        for list in &lists {
            for _ in 0..16 {
                renderer.render(list).unwrap();
            }
            let pixels = renderer.read_pixels();
            // The middle 4 by 4 pixels: at 40 units still well inside the wall.
            let mut sum = [0u32; 3];
            for y in 46..50 {
                for x in 46..50 {
                    let at = (y * 96 + x) * 4;
                    for (channel, total) in sum.iter_mut().enumerate() {
                        *total += u32::from(pixels[at + channel]);
                    }
                }
            }
            seen.push(sum.map(|total| total / 16));
        }
    }
    for (seen, drawn) in seen.iter().zip(["without ray tracing", "with ray tracing"]) {
        eprintln!("the shaded wall {drawn} from {distances:?}: {seen:?}");
        let brightness: Vec<u32> = seen.iter().map(|c| c.iter().sum()).collect();
        let (least, most) = (
            *brightness.iter().min().unwrap(),
            *brightness.iter().max().unwrap(),
        );
        assert!(
            most <= least + least / 8 + 6,
            "as bright from far as from near {drawn}: {seen:?} from {distances:?}"
        );
        // Not tinted differently near and far either (grey turning green).
        for colour in seen {
            let green_over_red = colour[1] as f32 / colour[0].max(1) as f32;
            let first = seen[0][1] as f32 / seen[0][0].max(1) as f32;
            assert!(
                (green_over_red - first).abs() < 0.1,
                "the same tint from far as from near {drawn}: {seen:?}"
            );
        }
    }
}

/// Run by hand: a porch railing's cap rail and its shadow on the rail
/// below, at Medium (FXAA, so the shadow's samples stand still) and High,
/// as PNGs in `$AXCENITY_AUDIT_OUT` (the railings thread's case,
/// 2026-12-25: a saw-tooth edge along the cap's shadow at Medium).
#[test]
#[ignore = "diagnostic: run by hand"]
fn a_railings_cap_shadow_at_medium_and_high() {
    let Some((device, queue)) = super::tests::test_gpu() else {
        return;
    };
    let out = std::env::var_os("AXCENITY_AUDIT_OUT")
        .map(std::path::PathBuf::from)
        .unwrap_or_else(std::env::temp_dir);
    std::fs::create_dir_all(&out).unwrap();
    let mut world = template_world();
    let plan = world.create(ClassName::FloorPlan).unwrap();
    world.set_parent(plan, Some(world.workspace())).unwrap();
    for (start, end) in [((16.0, 0.0), (30.0, 0.0)), ((30.0, 0.0), (30.0, 10.0))] {
        let railing = world.create(ClassName::PlanRailing).unwrap();
        for (name, value) in [
            ("Start", Value::Vector2(Vector2::new(start.0, start.1))),
            ("End", Value::Vector2(Vector2::new(end.0, end.1))),
        ] {
            world.set_property(railing, name, value).unwrap();
        }
        world.set_parent(railing, Some(plan)).unwrap();
    }
    generate(&mut world);
    let assets = test_assets();
    let camera = FlyCamera::looking_at(Vec3::new(27.6, 2.2, 3.4), Vec3::new(30.0, 1.6, 0.0));
    for quality in [Quality::Medium, Quality::High] {
        let mut settings = GraphicsSettings::preset(quality);
        settings.ray_tracing = Some(false);
        let mut renderer =
            TextureRenderer::with_graphics(&device, &queue, (WIDTH, HEIGHT), settings);
        let list = axcenity_scene::build_draw_list(&world, &assets, camera.to_render_camera());
        for _ in 0..24 {
            renderer.render(&list).unwrap();
        }
        let pixels = renderer.read_pixels();
        save(&out.join(format!("railing-{quality:?}.png")), &pixels);
        eprintln!("railing {quality:?}: mean {:?}", mean(&pixels));
    }
}

/// Seen from inside the room with an opening, looking out of it into
/// Lighting's grey distance fog: the room's own walls are clear (the fog is
/// the street's air, which doesn't fill the room), the street through the
/// opening is fogged, and there's no edge in the air at the opening (PR
/// 1831; the coordinator's doorway check, 2026-12-29). Saved as
/// `doorway-fog.png` and `doorway-clear.png` in `$AXCENITY_MARKS_OUT` (the
/// temp folder by default) for a look; prints the room's walls' and the
/// opening's means each way.
#[test]
#[ignore = "diagnostic: run by hand on a GPU, AXCENITY_MARKS_OUT for the pictures"]
fn a_foggy_street_seen_from_inside_a_room() {
    let Some((device, queue)) = super::tests::test_gpu() else {
        eprintln!("skipped: no graphics adapter on this machine");
        return;
    };
    let out = std::env::var_os("AXCENITY_MARKS_OUT")
        .map(std::path::PathBuf::from)
        .unwrap_or_else(std::env::temp_dir);
    std::fs::create_dir_all(&out).unwrap();
    let assets = test_assets();
    // From the back of the room, looking out of the opening (front wall,
    // z -4, x -2 to 2, 1 to 7 up) at the street.
    let camera = FlyCamera::looking_at(Vec3::new(0.0, 4.0, 2.5), Vec3::new(0.0, 3.0, -20.0));
    let mut means = Vec::new();
    for fog in [true, false] {
        let mut world = room_with_an_opening();
        if fog {
            let lighting = world.lighting();
            for (name, value) in [
                ("FogStart", Value::Number(0.0)),
                ("FogEnd", Value::Number(40.0)),
            ] {
                world.set_property(lighting, name, value).unwrap();
            }
        }
        let settings = GraphicsSettings {
            anti_aliasing: Some(axcenity_render::AntiAliasing::Off),
            ..GraphicsSettings::default()
        };
        let mut renderer =
            TextureRenderer::with_graphics(&device, &queue, (WIDTH, HEIGHT), settings);
        let mut particles = Particles::new();
        let surfaces = &mut |skip, paths: &[(Vector3, Vector3)]| {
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
        };
        let mut list = axcenity_scene::build_draw_list(&world, &assets, camera.to_render_camera());
        for _ in 0..WEATHER_FILLED {
            particles.add_weather(&mut list);
            particles.update_against(&world, 1.0 / 60.0, surfaces);
        }
        for _ in 0..24 {
            let mut list =
                axcenity_scene::build_draw_list(&world, &assets, camera.to_render_camera());
            particles.add_weather(&mut list);
            particles.update_against(&world, 1.0 / 60.0, surfaces);
            renderer.render(&list).unwrap();
        }
        let pixels = renderer.read_pixels();
        let name = if fog { "fog" } else { "clear" };
        save(&out.join(format!("doorway-{name}.png")), &pixels);
        // The opening is about the middle third across and the middle half
        // down; the room's walls are the frame's left and right sixths.
        let region = |columns: std::ops::Range<u32>, rows: std::ops::Range<u32>| {
            let mut sum = [0.0f64; 3];
            let mut count = 0.0;
            for row in rows {
                for column in columns.clone() {
                    let p = &pixels[((row * WIDTH + column) * 4) as usize..];
                    for c in 0..3 {
                        sum[c] += f64::from(p[c]);
                    }
                    count += 1.0;
                }
            }
            sum.map(|c| (c / count) as f32)
        };
        let walls = {
            let [l, r] = [
                region(0..WIDTH / 6, HEIGHT / 4..HEIGHT * 3 / 4),
                region(WIDTH * 5 / 6..WIDTH, HEIGHT / 4..HEIGHT * 3 / 4),
            ];
            [0, 1, 2].map(|c| (l[c] + r[c]) * 0.5)
        };
        let opening = region(WIDTH * 2 / 5..WIDTH * 3 / 5, HEIGHT * 2 / 5..HEIGHT * 3 / 5);
        eprintln!("doorway {name}: the room's walls {walls:?}, through the opening {opening:?}");
        means.push((walls, opening));
    }
    let ((fog_walls, fog_opening), (clear_walls, clear_opening)) = (means[0], means[1]);
    let off = |a: [f32; 3], b: [f32; 3]| (0..3).map(|c| (a[c] - b[c]).abs()).fold(0.0, f32::max);
    eprintln!(
        "the fog moves the room's walls by {} and the street through the opening by {}",
        off(fog_walls, clear_walls),
        off(fog_opening, clear_opening)
    );
    assert!(
        off(fog_opening, clear_opening) > 3.0 * off(fog_walls, clear_walls).max(2.0),
        "the street is foggy and the room clear: walls {fog_walls:?} against {clear_walls:?}, \
         opening {fog_opening:?} against {clear_opening:?}"
    );
}

/// The light bounced round the room in `world` (`DrawList::room_light`)
/// once its weather field is filled, the camera inside, as the player
/// draws it; each cell's sky, sun and lamps' share is printed in rows.
pub(super) fn filled_room_light(world: &World) -> axcenity_render::RoomLight {
    let assets = test_assets();
    let camera = FlyCamera::looking_at(Vec3::new(0.0, 5.0, -3.0), Vec3::new(0.0, 1.0, 3.5));
    let mut particles = Particles::new();
    let surfaces = &mut |skip, paths: &[(Vector3, Vector3)]| {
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
    };
    let mut light = None;
    for frame in 0..WEATHER_FILLED {
        let mut list = axcenity_scene::build_draw_list(world, &assets, camera.to_render_camera());
        list.time = frame as f32 / 60.0;
        particles.add_weather(&mut list);
        particles.update_against(world, 1.0 / 60.0, surfaces);
        particles.draw(&mut list, world, &assets);
        light = list.room_light.clone();
    }
    let light = light.expect("the rooms' light");
    for (name, k) in [("sky", 0), ("sun", 1), ("lamps", 2)] {
        for z in -6..=6 {
            let row: Vec<String> = (-7..=7)
                .map(|x| {
                    format!(
                        "{:5.1}",
                        room_light_at(&light, x as f32 + 0.5, z as f32 + 0.5)[k] * 100.0
                    )
                })
                .collect();
            eprintln!("{name} % z {z:3}: {}", row.join(""));
        }
    }
    light
}

/// What the room over `(x, z)` takes of the sky's, the sun's and the
/// lamps' light (each the mean of its RGB), 0 in no room.
fn room_light_at(light: &axcenity_render::RoomLight, x: f32, z: f32) -> [f32; 3] {
    let gx = (x - light.origin[0]).floor() as usize;
    let gz = (z - light.origin[1]).floor() as usize;
    let index = 3 * (gz * light.size as usize + gx);
    let mean = |entry: [f32; 4]| (entry[0] + entry[1] + entry[2]) / 3.0;
    [
        mean(light.cells[index]),
        mean(light.cells[index + 1]),
        mean(light.cells[index + 2]),
    ]
}

/// Daylight through a room's window bounces round it (`Lighting.RoomBounce`):
/// its floor takes some of the sky's light all over, more by the window
/// than at the back, and the sun's where it comes in; outside the room,
/// none (Paul's dark rooms, 2026-12-29: with ray traced GI off a white
/// room with a window read 12 of 255 inside, where about 60 is right).
#[test]
fn a_rooms_daylight_bounces_round_it() {
    let world = room_with_an_opening();
    let light = filled_room_light(&world);
    let by_window = room_light_at(&light, 0.5, -2.5);
    let back = room_light_at(&light, 0.5, 2.5);
    let outside = room_light_at(&light, 0.5, -6.5);
    eprintln!("by the window {by_window:?}, at the back {back:?}, outside {outside:?}");
    assert!(back[0] > 0.01, "the back takes none of the sky's: {back:?}");
    assert!(
        by_window[0] > back[0],
        "{by_window:?} by the window against {back:?}"
    );
    assert_eq!(outside, [0.0; 3], "outside the room: {outside:?}");
}

/// A window over a desk lights the room as one with nothing under it
/// does: the desk under the sill is what the cells along the wall find
/// over their floor, and until 2026-12-30 a room's sides were looked
/// across only up to that, so the window over it was never seen (a
/// furnished house's office found 3 units of its windows' 27, and its
/// floor, its furniture and a grey cube in it took no bounce).
#[test]
fn a_window_over_a_desk_lights_the_room() {
    let plain = filled_room_light(&room_with_a_window(3.0, 4.0));
    let mut world = room_with_a_window(3.0, 4.0);
    // A desk along the wall, its top just under the sill (the floor stands
    // a unit over the ground), two units deep.
    block(
        &mut world,
        Vector3::new(4.0, 0.3, 2.0),
        Vector3::new(0.0, 3.85, -2.5),
        [0.5, 0.4, 0.3],
    );
    let desk = filled_room_light(&world);
    for (x, z) in [(0.5, 0.5), (0.5, 2.5), (-3.5, 1.5)] {
        let (with, without) = (room_light_at(&desk, x, z), room_light_at(&plain, x, z));
        eprintln!("({x}, {z}): with the desk {with:?}, without {without:?}");
        assert!(
            without[0] > 0.004,
            "the plain room takes no sky at ({x}, {z}): {without:?}"
        );
        assert!(
            with[0] > 0.6 * without[0],
            "the desk hides the window from ({x}, {z}): {with:?} against {without:?}"
        );
    }
}

/// A closed room's bounce is none: no light comes in.
#[test]
fn a_closed_rooms_bounce_is_none() {
    let light = filled_room_light(&closed_room());
    for z in -4..=3 {
        for x in -5..=4 {
            let at = room_light_at(&light, x as f32 + 0.5, z as f32 + 0.5);
            assert_eq!(at, [0.0; 3], "the floor at ({x}, {z}) takes {at:?}");
        }
    }
}

/// A lamp in a closed room lights it round, by its walls' bounce, and
/// nothing outside it.
#[test]
fn a_lamps_light_bounces_round_its_room() {
    let mut world = closed_room();
    let holder = world.create(ClassName::Part).unwrap();
    world.set_parent(holder, Some(world.workspace())).unwrap();
    for (name, value) in [
        ("Size", Value::Vector3(Vector3::new(0.5, 0.5, 0.5))),
        ("Position", Value::Vector3(Vector3::new(0.0, 6.0, 0.0))),
        ("Anchored", Value::Bool(true)),
        ("CanCollide", Value::Bool(false)),
        ("Transparency", Value::Number(1.0)),
    ] {
        world.set_property(holder, name, value).unwrap();
    }
    let lamp = world.create(ClassName::PointLight).unwrap();
    world.set_parent(lamp, Some(holder)).unwrap();
    let light = filled_room_light(&world);
    let middle = room_light_at(&light, 0.5, 0.5);
    let corner = room_light_at(&light, -4.5, 2.5);
    let outside = room_light_at(&light, 0.5, -6.5);
    eprintln!("the lamp's bounce: middle {middle:?}, corner {corner:?}, outside {outside:?}");
    assert!(middle[2] > 0.0 && corner[2] > 0.0, "{middle:?}, {corner:?}");
    assert_eq!(middle[0], 0.0, "daylight in a closed room: {middle:?}");
    assert_eq!(outside, [0.0; 3], "outside the room: {outside:?}");
}
