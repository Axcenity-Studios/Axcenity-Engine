//! Weather in a world: rain wets the ground over time in the frames a host
//! draws and it dries after, a script sets the weather, and it saves with
//! the world.

use axcenity_core::{ClassName, EnumItem, InstanceId, Value, Vector3};
use axcenity_render::TextureRenderer;
use axcenity_scene::Particles;

use super::tests::{run_until, start_example_in, test_gpu};
use super::*;

/// A wide grey floor under a Weather that doesn't rain yet, eases over
/// `transition` seconds and rains as hard as it can when it does.
fn floor_under_weather(transition: f64) -> (World, InstanceId) {
    let mut world = World::new();
    let floor = world.create(ClassName::Part).unwrap();
    world.set_parent(floor, Some(world.workspace())).unwrap();
    for (name, value) in [
        ("Size", Value::Vector3(Vector3::new(400.0, 1.0, 400.0))),
        ("Position", Value::Vector3(Vector3::new(0.0, -0.5, 0.0))),
        ("Anchored", Value::Bool(true)),
    ] {
        world.set_property(floor, name, value).unwrap();
    }
    let weather = world.create(ClassName::Weather).unwrap();
    world.set_parent(weather, Some(world.lighting())).unwrap();
    for (name, value) in [
        ("Precipitation", falling("None")),
        ("Intensity", Value::Number(1.0)),
        ("TransitionTime", Value::Number(transition)),
    ] {
        world.set_property(weather, name, value).unwrap();
    }
    (world, weather)
}

fn falling(item: &str) -> Value {
    Value::EnumItem(EnumItem {
        enum_name: "Precipitation".to_owned(),
        item: item.to_owned(),
    })
}

/// The middle brightness of the frame (the floor's, whatever raindrops
/// cross it), as a host draws it after moving its particles on by
/// `seconds`.
fn floor_brightness(
    renderer: &mut TextureRenderer,
    particles: &mut Particles,
    world: &World,
    seconds: f32,
) -> u32 {
    let folder = std::env::temp_dir().join(format!(
        "axcenity-weather-{}",
        axcenity_platform::process_id()
    ));
    std::fs::create_dir_all(&folder).unwrap();
    let assets = Assets::new(&folder);
    // Particles move at most a quarter of a second a frame.
    let mut left = seconds;
    while left > 0.0 {
        particles.update(world, left.min(0.25));
        left -= 0.25;
    }
    let camera = FlyCamera::looking_at(Vec3::new(0.0, 20.0, 12.0), Vec3::ZERO);
    let mut list = axcenity_scene::build_draw_list(world, &assets, camera.to_render_camera());
    list.sprites = particles.sprites(world, &assets);
    particles.add_weather(&mut list);
    renderer.render(&list).unwrap();
    let mut brightness: Vec<u32> = renderer
        .read_pixels()
        .chunks(4)
        .map(|pixel| pixel[..3].iter().map(|&c| u32::from(c)).sum())
        .collect();
    brightness.sort_unstable();
    brightness[brightness.len() / 2]
}

#[test]
fn rain_wets_the_ground_over_time_and_it_dries_after() {
    let Some((device, queue)) = test_gpu() else {
        eprintln!("skipped: no graphics adapter on this machine");
        return;
    };
    let mut renderer = TextureRenderer::new(&device, &queue, 160, 90);
    let (mut world, weather) = floor_under_weather(2.0);
    let mut particles = Particles::new();
    // The renderer's first frame isn't quite its settled one (on lavapipe
    // the floor's median is a step brighter, weather or none), so the dry
    // look to come back to is the second frame's.
    floor_brightness(&mut renderer, &mut particles, &world, 0.25);
    let dry = floor_brightness(&mut renderer, &mut particles, &world, 0.25);
    assert!(
        !particles.is_active(&world),
        "dry and settled: no frames needed"
    );

    world
        .set_property(weather, "Precipitation", falling("Rain"))
        .unwrap();
    let mut wetting = Vec::new();
    for _ in 0..3 {
        wetting.push(floor_brightness(
            &mut renderer,
            &mut particles,
            &world,
            0.75,
        ));
    }
    assert!(particles.is_active(&world), "it's raining");
    assert!(
        dry > wetting[0] && wetting[0] > wetting[1] && wetting[1] >= wetting[2],
        "darker as it wets: {dry} dry, then {wetting:?}"
    );

    world
        .set_property(weather, "Precipitation", falling("None"))
        .unwrap();
    let drying = floor_brightness(&mut renderer, &mut particles, &world, 1.0);
    let dried = floor_brightness(&mut renderer, &mut particles, &world, 1.5);
    assert!(
        wetting[2] < drying && drying < dried,
        "lighter as it dries: {} soaked, {drying}, {dried}",
        wetting[2]
    );
    assert_eq!(dried, dry, "dry again");
    assert!(!particles.is_active(&world));
}

#[test]
fn a_script_sets_the_weather_and_it_saves_with_the_world() {
    let (mut world, mut scripts, folder) = start_example_in("part");
    let (mut physics, mut clock) = (Physics::new(), 0);
    assert!(
        axcenity_scene::build_draw_list(
            &world,
            &Assets::new(&folder),
            FlyCamera::looking_at(Vec3::new(0.0, 10.0, 10.0), Vec3::ZERO).to_render_camera()
        )
        .weather
        .is_clear(),
        "no Weather, no weather"
    );

    let script = world.create(ClassName::Script).unwrap();
    world
        .set_parent(script, Some(world.server_script_service()))
        .unwrap();
    scripts.start_script(
        &mut world,
        script,
        "scripts/snow.server.lua",
        "local weather = Instance.new(\"Weather\")\n\
         weather.Precipitation = Enum.Precipitation.Snow\n\
         weather.Intensity = 0.25\n\
         weather.SnowCover = 0.75\n\
         weather.Parent = game.Lighting\n\
         print(weather.Precipitation == Enum.Precipitation.Snow)",
    );
    run_until(&mut world, &mut scripts, &mut physics, &mut clock, 0.1);
    let printed: Vec<String> = scripts
        .take_output()
        .into_iter()
        .map(|line| line.text)
        .collect();
    assert!(printed.contains(&"true".to_owned()), "{printed:?}");

    let drawn = |world: &World| {
        axcenity_scene::build_draw_list(
            world,
            &Assets::new(&folder),
            FlyCamera::looking_at(Vec3::new(0.0, 10.0, 10.0), Vec3::ZERO).to_render_camera(),
        )
        .weather
    };
    let snowy = axcenity_render::Weather {
        wetness: 0.0,
        snow: 0.75,
        snow_thickness: axcenity_render::DEFAULT_SNOW_THICKNESS,
        snow_shares: axcenity_render::DEFAULT_SNOW_SHARES,
        rain: 0.0,
        snowfall: 0.25,
        lightning: 0.0,
    };
    assert_eq!(drawn(&world), snowy);

    axcenity_project::save_world(&folder, &world).unwrap();
    let reloaded = axcenity_project::load(&folder).unwrap().world;
    let weather = reloaded
        .find_first_child(reloaded.lighting(), "Weather")
        .and_then(|id| reloaded.get(id))
        .expect("the Weather saved");
    assert_eq!(
        weather.property("Precipitation"),
        Some(&falling("Snow")),
        "its Precipitation saved"
    );
    assert_eq!(drawn(&reloaded), snowy, "and draws the same");
}

/// Moves `particles` on by a sixtieth of a second against the world's real
/// surfaces (physics' `surface_hits`, as a host passes them).
fn step_against_the_world(particles: &mut Particles, world: &World, assets: &Assets) {
    particles.update_against(world, 1.0 / 60.0, &mut |skip, paths| {
        axcenity_physics::surface_hits(world, assets, skip, paths)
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
}

/// [`floor_under_weather`] under half a unit of old snow, and an unanchored
/// crate (2 units a side) standing on the floor at the origin.
fn crate_in_the_snow() -> (World, InstanceId, InstanceId) {
    let (mut world, weather) = floor_under_weather(0.0);
    for (name, value) in [("SnowCover", 1.0), ("SnowThickness", 0.5)] {
        world
            .set_property(weather, name, Value::Number(value))
            .unwrap();
    }
    let crate_ = world.create(ClassName::Part).unwrap();
    world.set_parent(crate_, Some(world.workspace())).unwrap();
    for (name, value) in [
        ("Size", Value::Vector3(Vector3::new(2.0, 2.0, 2.0))),
        ("Position", Value::Vector3(Vector3::new(0.0, 1.0, 0.0))),
        ("Anchored", Value::Bool(false)),
    ] {
        world.set_property(crate_, name, value).unwrap();
    }
    (world, weather, crate_)
}

#[test]
fn a_crate_leaves_its_own_print_in_the_snow_on_a_floor() {
    let Some((device, queue)) = test_gpu() else {
        eprintln!("skipped: no graphics adapter on this machine");
        return;
    };
    let mut renderer = TextureRenderer::new(&device, &queue, 160, 90);
    let (mut world, _, crate_) = crate_in_the_snow();
    let folder = std::env::temp_dir().join(format!(
        "axcenity-prints-{}",
        axcenity_platform::process_id()
    ));
    std::fs::create_dir_all(&folder).unwrap();
    let assets = Assets::new(&folder);
    let mut particles = Particles::new();
    // Looking straight down on where the crate stands, from 9 units up.
    let camera = FlyCamera::looking_at(Vec3::new(0.0, 9.0, 0.3), Vec3::ZERO);
    let mut draw = |world: &World, particles: &mut Particles| {
        let mut list = axcenity_scene::build_draw_list(world, &assets, camera.to_render_camera());
        particles.add_weather(&mut list);
        renderer.render(&list).unwrap();
        (list, renderer.read_pixels())
    };
    // The host draws (which tells the weather where the camera is), then
    // moves its particles on.
    draw(&world, &mut particles);
    step_against_the_world(&mut particles, &world, &assets);
    let (list, _) = draw(&world, &mut particles);
    let prints = list.weather_field.as_ref().and_then(|f| f.prints.as_ref());
    assert!(prints.is_some(), "the crate presses the snow it stands in");

    // The crate is put far away, and its print stays. (A few more updates,
    // as a host runs.)
    world
        .set_property(
            crate_,
            "Position",
            Value::Vector3(Vector3::new(60.0, 1.0, 0.0)),
        )
        .unwrap();
    for _ in 0..40 {
        step_against_the_world(&mut particles, &world, &assets);
    }
    let (_, pixels) = draw(&world, &mut particles);
    let brightness = |x: i32, y: i32| -> u32 {
        pixels[(y as usize * 160 + x as usize) * 4..][..3]
            .iter()
            .map(|&c| u32::from(c))
            .sum()
    };
    // A unit is about 11.5 pixels. The print's floor is the middle of the
    // frame, and the snow 3 units east and west of it is untrodden.
    let unit = 11.5;
    let untrodden = brightness(80 - 34, 45).min(brightness(80 + 34, 45));
    let floor = brightness(80, 45);
    assert!(
        floor + 12 < untrodden,
        "the print's packed floor is darker: {floor} against {untrodden}"
    );
    // It's the crate's square, a unit each way from its middle: packed 0.6
    // of a unit out and untrodden 1.5 out, along x and along z.
    for (dx, dy) in [(1, 0), (-1, 0), (0, 1), (0, -1)] {
        let at = |units: f32| {
            let pixels = (units * unit) as i32;
            brightness(80 + dx * pixels, 45 + dy * pixels)
        };
        assert!(at(0.6) + 8 < untrodden, "inside, {dx} {dy}: {}", at(0.6));
        assert!(at(1.5) + 25 > untrodden, "outside, {dx} {dy}: {}", at(1.5));
    }
    // And a hollow: the wall away from the sun, a unit east of the middle,
    // is in its own shade.
    let wall = (88..=94).map(|x| brightness(x, 45)).min().unwrap();
    assert!(
        wall + 60 < untrodden,
        "its east wall: {wall} against {untrodden}"
    );
}

/// Run with `cargo test -p axcenity-player prints_cost_against_the_world --
/// --ignored --nocapture`: a host's particle update in a world of 2,000
/// anchored parts with 20 crates dragged through the snow, the ground under
/// them found by physics, against the same with footprints off.
#[test]
#[ignore = "a measurement, not a check"]
fn prints_cost_against_the_world() {
    let run = |footprints: bool| {
        let (mut world, weather, first) = crate_in_the_snow();
        world
            .set_property(weather, "FootprintsEnabled", Value::Bool(footprints))
            .unwrap();
        let folder = std::env::temp_dir().join(format!(
            "axcenity-prints-{}",
            axcenity_platform::process_id()
        ));
        std::fs::create_dir_all(&folder).unwrap();
        let assets = Assets::new(&folder);
        let mut crates = vec![first];
        for index in 0..2019 {
            let part = world.create(ClassName::Part).unwrap();
            world.set_parent(part, Some(world.workspace())).unwrap();
            // 19 more crates to drag, and a town of anchored blocks.
            let anchored = index >= 19;
            let at = if anchored {
                Vector3::new(
                    (index % 50) as f32 * 6.0 - 150.0,
                    2.0,
                    (index / 50) as f32 * 6.0 + 40.0,
                )
            } else {
                Vector3::new(index as f32 * 2.0 - 20.0, 0.5, 0.0)
            };
            for (name, value) in [
                ("Size", Value::Vector3(Vector3::new(1.0, 1.0, 1.0))),
                ("Position", Value::Vector3(at)),
                ("Anchored", Value::Bool(anchored)),
            ] {
                world.set_property(part, name, value).unwrap();
            }
            if !anchored {
                crates.push(part);
            }
        }
        let mut particles = Particles::new();
        let camera = FlyCamera::looking_at(Vec3::new(0.0, 9.0, 0.3), Vec3::ZERO);
        let mut list = axcenity_scene::build_draw_list(&world, &assets, camera.to_render_camera());
        particles.add_weather(&mut list);
        step_against_the_world(&mut particles, &world, &assets);
        let frames = 300;
        let mut spent = std::time::Duration::ZERO;
        for frame in 0..frames {
            for (index, &part) in crates.iter().enumerate() {
                let at = Vector3::new(
                    index as f32 * 2.0 - 20.0,
                    if index == 0 { 1.0 } else { 0.5 },
                    -10.0 + frame as f32 / 15.0,
                );
                world
                    .set_property(part, "Position", Value::Vector3(at))
                    .unwrap();
            }
            let started = web_time::Instant::now();
            step_against_the_world(&mut particles, &world, &assets);
            spent += started.elapsed();
        }
        spent.as_secs_f64() * 1e6 / frames as f64
    };
    let (off, on) = (run(false), run(true));
    println!(
        "an update against 2,020 parts: {on:.0} us with prints, {off:.0} us with footprints off ({:.0} us for the prints)",
        on - off
    );
}

/// Run with `cargo test -p axcenity-player sky_occlusion_cost_against_the_world
/// -- --ignored --nocapture`: a host's particle update in clear, still
/// weather, walking at 16 units a second through a town of 2,000 anchored
/// blocks whose roofs physics finds, with Lighting's `SkyOcclusion` on (the
/// roof field kept for the sky's light) against off (nothing to do), and
/// against rain with it off (the same rays the weather already cast).
#[test]
#[ignore = "a measurement, not a check"]
fn sky_occlusion_cost_against_the_world() {
    let run = |sky_occlusion: bool, rain: bool| {
        let mut world = World::new();
        world
            .set_property(world.lighting(), "SkyOcclusion", Value::Bool(sky_occlusion))
            .unwrap();
        if rain {
            let weather = world.create(ClassName::Weather).unwrap();
            world.set_parent(weather, Some(world.lighting())).unwrap();
            world
                .set_property(weather, "TransitionTime", Value::Number(0.0))
                .unwrap();
        }
        let folder = std::env::temp_dir().join(format!("axcenity-sky-{}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        let assets = Assets::new(&folder);
        for index in 0..2000 {
            let part = world.create(ClassName::Part).unwrap();
            world.set_parent(part, Some(world.workspace())).unwrap();
            let at = Vector3::new(
                (index % 50) as f32 * 6.0 - 150.0,
                2.0,
                (index / 50) as f32 * 6.0 - 120.0,
            );
            for (name, value) in [
                ("Size", Value::Vector3(Vector3::new(4.0, 4.0, 4.0))),
                ("Position", Value::Vector3(at)),
                ("Anchored", Value::Bool(true)),
            ] {
                world.set_property(part, name, value).unwrap();
            }
        }
        let mut particles = Particles::new();
        let walked = |frame: usize| Vec3::new(-100.0 + frame as f32 * 16.0 / 60.0, 1.7, 3.0);
        let mut list = axcenity_scene::build_draw_list(
            &world,
            &assets,
            FlyCamera::looking_at(walked(0), walked(0) + Vec3::X).to_render_camera(),
        );
        particles.add_weather(&mut list);
        step_against_the_world(&mut particles, &world, &assets);
        let frames = 600;
        let mut spent = Vec::new();
        for frame in 1..=frames {
            list.camera =
                FlyCamera::looking_at(walked(frame), walked(frame) + Vec3::X).to_render_camera();
            let started = std::time::Instant::now();
            particles.add_weather(&mut list);
            step_against_the_world(&mut particles, &world, &assets);
            spent.push(started.elapsed().as_secs_f64() * 1e6);
        }
        // The field is sent whatever SkyOcclusion says (since 2026-12-24,
        // so GI keeps its doubted probes to the sky the field sees).
        assert!(list.weather_field.is_some());
        let mean = spent.iter().sum::<f64>() / frames as f64;
        let filled = spent[360..].iter().sum::<f64>() / (frames - 360) as f64;
        spent.sort_by(f64::total_cmp);
        (mean, filled, spent[frames / 2], spent[frames * 99 / 100])
    };
    for (name, sky_occlusion, rain) in [
        ("clear, SkyOcclusion off", false, false),
        ("clear, SkyOcclusion on", true, false),
        ("rain, SkyOcclusion off", false, true),
    ] {
        let (mean, filled, median, slowest) = run(sky_occlusion, rain);
        println!(
            "{name:<24} mean {mean:>6.0} us, past 6 s {filled:>6.0} us, median {median:>6.0} us, slowest in 100 {slowest:>6.0} us"
        );
    }
}

/// A hall 8 wide, 6 high and 12 deep, open toward +Z, on wide ground, as
/// anchored parts.
fn hall_on_ground(world: &mut World) {
    let mut block = |size: Vector3, at: Vector3| {
        let part = world.create(ClassName::Part).unwrap();
        world.set_parent(part, Some(world.workspace())).unwrap();
        for (name, value) in [
            ("Size", Value::Vector3(size)),
            ("Position", Value::Vector3(at)),
            ("Anchored", Value::Bool(true)),
        ] {
            world.set_property(part, name, value).unwrap();
        }
    };
    block(
        Vector3::new(600.0, 1.0, 600.0),
        Vector3::new(0.0, -0.5, 0.0),
    );
    // Two side walls, the back wall and the roof.
    block(Vector3::new(0.5, 6.0, 12.5), Vector3::new(-4.25, 3.0, -6.0));
    block(Vector3::new(0.5, 6.0, 12.5), Vector3::new(4.25, 3.0, -6.0));
    block(Vector3::new(9.0, 6.0, 0.5), Vector3::new(0.0, 3.0, -12.25));
    block(Vector3::new(9.0, 0.5, 12.5), Vector3::new(0.0, 6.25, -6.0));
}

/// A room's back wall seen through its open end is as dark from 60 units
/// away as from 4 (Paul, 2026-12-23: a windowless room's light changed a
/// lot with distance): with Lighting's `SkyOcclusion`, past the near
/// field's 64 units the far field keeps the sky's light out of it too, so
/// it doesn't brighten as the camera backs away. Off, the sky lights it.
#[test]
fn a_rooms_back_wall_is_as_dark_seen_from_far_as_from_near() {
    let Some((device, queue)) = test_gpu() else {
        eprintln!("skipped: no graphics adapter on this machine");
        return;
    };
    let folder = std::env::temp_dir().join(format!("axcenity-hall-{}", std::process::id()));
    std::fs::create_dir_all(&folder).unwrap();
    let assets = Assets::new(&folder);
    let mut renderer = TextureRenderer::new(&device, &queue, 96, 96);
    let mut back_wall = |sky_occlusion: bool, distance: f32| {
        let mut world = World::new();
        world
            .set_property(world.lighting(), "SkyOcclusion", Value::Bool(sky_occlusion))
            .unwrap();
        hall_on_ground(&mut world);
        let camera =
            FlyCamera::looking_at(Vec3::new(0.0, 3.0, distance), Vec3::new(0.0, 3.0, -12.0));
        let mut particles = Particles::new();
        let mut list = axcenity_scene::build_draw_list(&world, &assets, camera.to_render_camera());
        // Long enough for the near grid and the far field to fill.
        for _ in 0..320 {
            particles.add_weather(&mut list);
            step_against_the_world(&mut particles, &world, &assets);
        }
        particles.add_weather(&mut list);
        renderer.render(&list).unwrap();
        renderer.render(&list).unwrap();
        let pixels = renderer.read_pixels();
        let middle = (48 * 96 + 48) * 4;
        pixels[middle..middle + 3]
            .iter()
            .map(|&c| u32::from(c))
            .sum::<u32>()
    };
    let distances = [4.0, 12.0, 24.0, 36.0, 60.0];
    let on: Vec<u32> = distances.iter().map(|&d| back_wall(true, d)).collect();
    let off: Vec<u32> = distances.iter().map(|&d| back_wall(false, d)).collect();
    eprintln!("back wall from {distances:?}: SkyOcclusion on {on:?}, off {off:?}");
    let (least, most) = (*on.iter().min().unwrap(), *on.iter().max().unwrap());
    assert!(
        most <= least + least / 4 + 6,
        "as dark from far as from near: {on:?} from {distances:?}"
    );
    for (on, off) in on.iter().zip(&off) {
        assert!(
            on * 2 < *off,
            "darker than lit by the whole sky: {on} against {off}"
        );
    }
}

/// How much of the dark trees behind the rain it shows on (by more than 2
/// of 255), at least, and the most it brightens one pixel: faint streaks,
/// not white sticks.
const STREAKS_SHOW_ON: f32 = 0.018;
const STREAK_BRIGHTEST: f32 = 64.0;

#[test]
fn rain_shows_as_faint_streaks_against_dark_trees() {
    let Some((device, queue)) = test_gpu() else {
        eprintln!("skipped: no graphics adapter on this machine");
        return;
    };
    // Rain falling hard in front of a dark green wall (a forest's edge) 20
    // units off, under Overgrown Street's clouds (Cover 0.8, Density
    // 0.28), seen from a player's eyes at 960 by 540.
    let (w, h) = (960u32, 540u32);
    let mut renderer = TextureRenderer::new(&device, &queue, w, h);
    let (mut world, weather) = floor_under_weather(0.0);
    world
        .set_property(weather, "Precipitation", falling("Rain"))
        .unwrap();
    let wall = world.create(ClassName::Part).unwrap();
    world.set_parent(wall, Some(world.workspace())).unwrap();
    for (name, value) in [
        ("Size", Value::Vector3(Vector3::new(80.0, 9.0, 1.0))),
        ("Position", Value::Vector3(Vector3::new(0.0, 4.5, -20.0))),
        ("Anchored", Value::Bool(true)),
        (
            "Color",
            Value::Color3(axcenity_core::Color3::new(0.08, 0.14, 0.06)),
        ),
    ] {
        world.set_property(wall, name, value).unwrap();
    }
    let clouds = world.create(ClassName::Clouds).unwrap();
    world.set_parent(clouds, Some(world.lighting())).unwrap();
    world
        .set_property(clouds, "Cover", Value::Number(0.8))
        .unwrap();
    world
        .set_property(clouds, "Density", Value::Number(0.28))
        .unwrap();
    let folder =
        std::env::temp_dir().join(format!("axcenity-rain-{}", axcenity_platform::process_id()));
    std::fs::create_dir_all(&folder).unwrap();
    let assets = Assets::new(&folder);
    let mut particles = Particles::new();
    for _ in 0..16 {
        particles.update(&world, 0.25);
    }
    let camera = FlyCamera::looking_at(Vec3::new(0.0, 1.7, 0.0), Vec3::new(0.0, 4.5, -20.0));
    let mut list = axcenity_scene::build_draw_list(&world, &assets, camera.to_render_camera());
    list.sprites = particles.sprites(&world, &assets);
    particles.add_weather(&mut list);
    let mut shoot = |list: &axcenity_render::DrawList| {
        renderer.render(list).unwrap();
        renderer.render(list).unwrap();
        renderer.read_pixels()
    };
    let rain = shoot(&list);
    let mut unseen = list.clone();
    unseen.sprites.clear();
    let behind = shoot(&unseen);
    let luma =
        |p: &[u8]| 0.2126 * f32::from(p[0]) + 0.7152 * f32::from(p[1]) + 0.0722 * f32::from(p[2]);
    // The wall's rows, under the horizon and over the floor.
    let (mut shown, mut brightest, mut count) = (0, 0.0f32, 0);
    for y in 300..500 {
        for x in 0..w as usize {
            let i = (y * w as usize + x) * 4;
            let lift = luma(&rain[i..]) - luma(&behind[i..]);
            if lift.abs() > 2.0 {
                shown += 1;
            }
            brightest = brightest.max(lift);
            count += 1;
        }
    }
    let shown = shown as f32 / count as f32;
    eprintln!(
        "streaks over {:.2}% of the trees, brightest {brightest:.1}",
        100.0 * shown
    );
    // Until 2026-12-25 (round 3) the nearest streaks, wide enough to see,
    // were faded out to 10 units and the rest were thinner than a pixel:
    // 1.1% here, and on Paul's PC at 1080p under one level anywhere.
    assert!(
        shown > STREAKS_SHOW_ON,
        "rain shows over {shown} of the trees"
    );
    assert!(
        brightest < STREAK_BRIGHTEST,
        "no streak is a white stick: {brightest}"
    );
}
