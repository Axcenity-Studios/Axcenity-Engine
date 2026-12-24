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

fn wall(world: &mut World, plan: InstanceId, from: (f32, f32), to: (f32, f32)) -> InstanceId {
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

fn block(world: &mut World, size: Vector3, at: Vector3, color: [f32; 3]) {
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
fn template_world() -> World {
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
    let out = std::env::var_os("AXCENITY_MARKS_OUT")
        .map(std::path::PathBuf::from)
        .unwrap_or_else(std::env::temp_dir);
    std::fs::create_dir_all(&out).unwrap();
    let variants: [Variant; 11] = [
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
        ("matte-walls", |_, _, r| *r = 0.85),
        ("plastic-walls", |_, _, r| *r = 0.5),
        ("no-ray-tracing", |s, _, _| s.ray_tracing = Some(false)),
    ];
    let scenes: [Scene; 7] = [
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
    ];
    let assets = Assets::new(std::env::temp_dir());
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
            axcenity_procedural::Generators::default().update(&mut world, &assets);
            let mut settings = everything_on();
            let mut wall_roughness = -1.0;
            change(&mut settings, &mut world, &mut wall_roughness);
            let mut renderer =
                TextureRenderer::with_graphics(&device, &queue, (WIDTH, HEIGHT), settings);
            let mut particles = Particles::new();
            let mut pixels = Vec::new();
            for _ in 0..frames {
                let mut list =
                    axcenity_scene::build_draw_list(&world, &assets, camera.to_render_camera());
                if wall_roughness >= 0.0 {
                    for item in &mut list.items {
                        // The plain walls' SmoothPlastic.
                        if (item.material.roughness - 0.2).abs() < 1e-3 {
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
    let (device, queue) = super::tests::test_gpu().expect("a graphics adapter");
    let assets = Assets::new(std::env::temp_dir());
    let settings = GraphicsSettings {
        ray_traced_global_illumination: Some(gi),
        anti_aliasing: Some(axcenity_render::AntiAliasing::Off),
        ..GraphicsSettings::default()
    };
    let mut renderer = TextureRenderer::with_graphics(&device, &queue, (96, 96), settings);
    let mut particles = Particles::new();
    for _ in 0..48 {
        let mut list = axcenity_scene::build_draw_list(world, &assets, camera.to_render_camera());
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
    if super::tests::test_gpu().is_none() {
        eprintln!("skipped: no graphics adapter on this machine");
        return;
    }
    let (mut world, _) = open_room();
    axcenity_procedural::Generators::default()
        .update(&mut world, &Assets::new(std::env::temp_dir()));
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
    axcenity_procedural::Generators::default()
        .update(&mut world, &Assets::new(std::env::temp_dir()));
    world
}

/// A closed room (no window, no door, a ceiling) stays dark inside with
/// ray traced GI on: none of the sunlit yard's light bleeds through its
/// walls or ceiling, and it's no brighter than with GI off, which lights
/// it with the sky under a roof alone (`SKY_UNDER_ROOF`). The light the
/// probes doubt goes to the sky only where nothing is over the spot
/// (Paul, 2026-12-24: "test it in a closed room to make sure there is no
/// bleed").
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
    // software GI path this was 64 on against 68 off, brightest 119
    // against 131 (2026-12-24); the open room's shade is about 230.
    assert!(
        mean(&on) <= mean(&off) * 1.1,
        "GI brightened the closed room: mean {} against {} off",
        mean(&on),
        mean(&off)
    );
    assert!(
        brightest(&on) as f32 <= brightest(&off) as f32 * 1.15,
        "a spot in the closed room is lit through its walls: {} against {} off",
        brightest(&on),
        brightest(&off)
    );
    assert!(
        mean(&on) < 120.0,
        "the closed room isn't dark: mean {}",
        mean(&on)
    );
}
