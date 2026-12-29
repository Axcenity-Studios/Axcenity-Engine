//! Diagnostic (ignored, run by hand): rooms drawn with the light bounced
//! round them (`Lighting.RoomBounce`) and without, at one fixed exposure
//! and with Play's automatic exposure, as PNGs in `$AXCENITY_SNAPSHOTS`
//! (default: the temp folder), with each picture's mean and the frame's
//! cost printed. Ray traced GI off, as at High.

use std::path::PathBuf;

use axcenity_core::{ClassName, EnumItem, InstanceId, Value, Vector2, Vector3};
use axcenity_render::{GraphicsSettings, Quality, RayTracedGlobalIllumination, TextureRenderer};
use axcenity_scene::Particles;

use super::wall_marks_tests::{WEATHER_FILLED, block, generate, template_world, test_assets, wall};
use super::*;

const SIZE: (u32, u32) = (480, 270);

/// A wall from one point to another.
type Wall = ((f32, f32), (f32, f32));
/// An opening: the wall's index, kind, offset, width, height and sill.
type Opening<'a> = (usize, &'a str, f32, f32, f32, f32);
/// A box of the picture to measure: its name and its corners.
type Measured<'a> = (&'a str, (u32, u32), (u32, u32));

/// A floor plan of `walls` (each from, to), 10 high and a unit thick, with
/// a ceiling, its rooms' walls painted white, on green ground; `openings`
/// in them (the wall's index, kind, offset, width, height, sill).
fn plan(
    walls: &[Wall],
    rooms: &[(f32, f32)],
    openings: &[Opening],
    clock: f64,
    door_open: f32,
) -> World {
    let mut world = template_world();
    block(
        &mut world,
        Vector3::new(400.0, 1.0, 400.0),
        Vector3::new(0.0, -0.5, 0.0),
        [0.2, 0.35, 0.12],
    );
    world
        .set_property(world.lighting(), "AutoExposure", Value::Bool(false))
        .unwrap();
    world
        .set_property(world.lighting(), "ClockTime", Value::Number(clock))
        .unwrap();
    let plan = world.create(ClassName::FloorPlan).unwrap();
    world.set_parent(plan, Some(world.workspace())).unwrap();
    let ids: Vec<InstanceId> = walls
        .iter()
        .map(|&(from, to)| wall(&mut world, plan, from, to))
        .collect();
    for &point in rooms {
        let room = world.create(ClassName::PlanRoom).unwrap();
        for (name, value) in [
            ("Point", Value::Vector2(Vector2::new(point.0, point.1))),
            ("Ceiling", Value::Bool(true)),
            ("PaintWalls", Value::Bool(true)),
            (
                "WallPaint",
                Value::Color3(axcenity_core::Color3::new(0.92, 0.92, 0.9)),
            ),
        ] {
            world.set_property(room, name, value).unwrap();
        }
        world.set_parent(room, Some(plan)).unwrap();
    }
    for &(wall, kind, offset, width, height, sill) in openings {
        let opening = world.create(ClassName::PlanOpening).unwrap();
        for (name, value) in [
            ("Wall", Value::Instance(Some(ids[wall]))),
            (
                "Kind",
                Value::EnumItem(EnumItem {
                    enum_name: "PlanOpeningKind".to_owned(),
                    item: kind.to_owned(),
                }),
            ),
            ("Offset", Value::Number(f64::from(offset))),
            ("Width", Value::Number(f64::from(width))),
            ("Height", Value::Number(f64::from(height))),
            ("Sill", Value::Number(f64::from(sill))),
            ("Glazed", Value::Bool(kind == "Window")),
            ("Open", Value::Number(f64::from(door_open))),
        ] {
            world.set_property(opening, name, value).unwrap();
        }
        world.set_parent(opening, Some(plan)).unwrap();
    }
    generate(&mut world);
    world
}

/// A white room 20 by 16 with a window 8 wide in its east wall (+X), at
/// `clock`.
fn white_room(clock: f64) -> World {
    plan(
        &[
            ((-10.0, -8.0), (10.0, -8.0)),
            ((10.0, -8.0), (10.0, 8.0)),
            ((10.0, 8.0), (-10.0, 8.0)),
            ((-10.0, 8.0), (-10.0, -8.0)),
        ],
        &[(0.0, 0.0)],
        &[(1, "Window", 8.0, 8.0, 5.0, 3.0)],
        clock,
        0.0,
    )
}

/// A hall 8 wide and 40 long with one window at its east end.
fn hall() -> World {
    plan(
        &[
            ((-20.0, -4.0), (20.0, -4.0)),
            ((20.0, -4.0), (20.0, 4.0)),
            ((20.0, 4.0), (-20.0, 4.0)),
            ((-20.0, 4.0), (-20.0, -4.0)),
        ],
        &[(0.0, 0.0)],
        &[(1, "Window", 4.0, 5.0, 5.0, 3.0)],
        8.5,
        0.0,
    )
}

/// Two rooms side by side, the east one with the window, and a door
/// between them, standing open if `open` and shut if not.
fn two_rooms(open: bool) -> World {
    let openings = [
        (1, "Window", 8.0, 8.0, 5.0, 3.0),
        (4, "Door", 8.0, 4.0, 8.0, 0.0),
    ];
    plan(
        &[
            ((-10.0, -8.0), (10.0, -8.0)),
            ((10.0, -8.0), (10.0, 8.0)),
            ((10.0, 8.0), (-10.0, 8.0)),
            ((-30.0, -8.0), (-10.0, -8.0)),
            ((-10.0, -8.0), (-10.0, 8.0)),
            ((-10.0, 8.0), (-30.0, 8.0)),
            ((-30.0, 8.0), (-30.0, -8.0)),
        ],
        &[(0.0, 0.0), (-20.0, 0.0)],
        &openings,
        8.5,
        if open { 90.0 } else { 0.0 },
    )
}

/// The white room with no window, at noon.
fn sealed() -> World {
    plan(
        &[
            ((-10.0, -8.0), (10.0, -8.0)),
            ((10.0, -8.0), (10.0, 8.0)),
            ((10.0, 8.0), (-10.0, 8.0)),
            ((-10.0, 8.0), (-10.0, -8.0)),
        ],
        &[(0.0, 0.0)],
        &[],
        12.0,
        0.0,
    )
}

/// A ceiling lamp in the middle of `world`'s room.
fn ceiling_lamp(world: &mut World) {
    let holder = world.create(ClassName::Part).unwrap();
    world.set_parent(holder, Some(world.workspace())).unwrap();
    for (name, value) in [
        ("Size", Value::Vector3(Vector3::new(1.0, 0.3, 1.0))),
        ("Position", Value::Vector3(Vector3::new(0.0, 8.5, 0.0))),
        ("Anchored", Value::Bool(true)),
        ("Transparency", Value::Number(1.0)),
        ("CanCollide", Value::Bool(false)),
    ] {
        world.set_property(holder, name, value).unwrap();
    }
    let lamp = world.create(ClassName::PointLight).unwrap();
    world
        .set_property(lamp, "Brightness", Value::Number(1.0))
        .unwrap();
    world
        .set_property(lamp, "Range", Value::Number(30.0))
        .unwrap();
    world.set_parent(lamp, Some(holder)).unwrap();
}

/// How `world` is drawn: with the bounce or without, and with Play's
/// automatic exposure or at the fixed exposure of 1.
#[derive(Clone, Copy)]
struct Variant {
    bounce: bool,
    auto_exposure: bool,
}

impl Variant {
    fn name(self) -> &'static str {
        match (self.bounce, self.auto_exposure) {
            (false, false) => "off",
            (true, false) => "on",
            (false, true) => "off-auto",
            (true, true) => "on-auto",
        }
    }
}

const VARIANTS: [Variant; 4] = [
    Variant {
        bounce: false,
        auto_exposure: false,
    },
    Variant {
        bounce: true,
        auto_exposure: false,
    },
    Variant {
        bounce: false,
        auto_exposure: true,
    },
    Variant {
        bounce: true,
        auto_exposure: true,
    },
];

/// What `world` looks like from `camera` in each of `variants`, RGBA,
/// drawn as the player draws it once its weather field is filled (once,
/// for all of them), ray traced GI off; and how long working out the light
/// bounced round its rooms took a frame, on average (milliseconds).
fn shots(world: &mut World, camera: &FlyCamera, variants: &[Variant]) -> Vec<(Vec<u8>, f64)> {
    let (device, queue) = super::tests::test_gpu().expect("a graphics adapter");
    let assets = test_assets();
    let settings = GraphicsSettings {
        ray_traced_global_illumination: Some(RayTracedGlobalIllumination::Off),
        ..GraphicsSettings::preset(Quality::High)
    };
    let mut particles = Particles::new();
    let mut time = 0.0f32;
    {
        let world = &*world;
        let surfaces =
            &mut |skip, paths: &[(Vector3, Vector3)]| surface_hits(world, &assets, skip, paths);
        let mut list = axcenity_scene::build_draw_list(world, &assets, camera.to_render_camera());
        for _ in 0..WEATHER_FILLED {
            particles.add_weather(&mut list);
            particles.update_against(world, 1.0 / 60.0, surfaces);
        }
    }
    let mut out = Vec::new();
    for variant in variants {
        let lighting = world.lighting();
        world
            .set_property(lighting, "RoomBounce", Value::Bool(variant.bounce))
            .unwrap();
        world
            .set_property(lighting, "AutoExposure", Value::Bool(variant.auto_exposure))
            .unwrap();
        let world = &*world;
        let surfaces =
            &mut |skip, paths: &[(Vector3, Vector3)]| surface_hits(world, &assets, skip, paths);
        let mut renderer = TextureRenderer::with_graphics(&device, &queue, SIZE, settings.clone());
        let mut spent = std::time::Duration::ZERO;
        // Two seconds: the room's light eases in over 0.6 of one.
        let frames = 60;
        for _ in 0..frames {
            time += 1.0 / 30.0;
            let mut list =
                axcenity_scene::build_draw_list(world, &assets, camera.to_render_camera());
            list.time = 30.0 + time;
            particles.add_weather(&mut list);
            particles.update_against(world, 1.0 / 30.0, surfaces);
            let started = std::time::Instant::now();
            particles.draw(&mut list, world, &assets);
            spent += started.elapsed();
            renderer.render(&list).unwrap();
        }
        out.push((
            renderer.read_pixels(),
            spent.as_secs_f64() * 1000.0 / frames as f64,
        ));
    }
    out
}

fn surface_hits(
    world: &World,
    assets: &axcenity_assets::Assets,
    skip: Option<InstanceId>,
    paths: &[(Vector3, Vector3)],
) -> Vec<Option<axcenity_scene::SurfaceHit>> {
    axcenity_physics::surface_hits(world, assets, skip, paths)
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
}

/// The mean (sRGB, 0 to 255) of each channel of `pixels` in the box from
/// `from` to `to` (pixels).
fn mean(pixels: &[u8], from: (u32, u32), to: (u32, u32)) -> [f32; 3] {
    let mut sum = [0.0f64; 3];
    let mut count = 0.0;
    for y in from.1..to.1 {
        for x in from.0..to.0 {
            let at = 4 * (y * SIZE.0 + x) as usize;
            for c in 0..3 {
                sum[c] += f64::from(pixels[at + c]);
            }
            count += 1.0;
        }
    }
    sum.map(|s| (s / count) as f32)
}

/// Draws `world` from `camera` in each [`VARIANTS`], writes each as
/// `<name>-<variant>.png`, and prints each box's mean.
fn both(name: &str, world: &mut World, camera: &FlyCamera, boxes: &[Measured]) {
    let folder =
        std::env::var_os("AXCENITY_SNAPSHOTS").map_or_else(std::env::temp_dir, PathBuf::from);
    for (variant, (pixels, cost)) in VARIANTS.iter().zip(shots(world, camera, &VARIANTS)) {
        let path = folder.join(format!("{name}-{}.png", variant.name()));
        super::tests::write_png(&path, &pixels, SIZE);
        let means: Vec<String> = boxes
            .iter()
            .map(|&(what, from, to)| {
                format!("{what} {:?}", mean(&pixels, from, to).map(|c| c.round()))
            })
            .collect();
        eprintln!(
            "{name} {}: {} ; room light {cost:.3} ms a frame",
            variant.name(),
            means.join(", ")
        );
    }
}

#[test]
#[ignore = "diagnostic: pictures of rooms with the bounce on and off"]
fn room_bounce_sheet() {
    if super::tests::test_gpu().is_none() {
        eprintln!("skipped: no graphics adapter on this machine");
        return;
    }
    let only = std::env::var("AXCENITY_ROOMS_ONLY").ok();
    let wanted = |name: &str| {
        only.as_deref()
            .is_none_or(|only| only.split(',').any(|n| n == name))
    };
    // From by the window, looking across the room at its back wall.
    let inside = FlyCamera::looking_at(Vec3::new(7.0, 5.0, -5.0), Vec3::new(-10.0, 3.0, 3.0));
    let boxes = [
        ("back wall", (60, 100), (360, 200)),
        ("floor", (60, 230), (420, 268)),
    ];
    for (name, clock) in [("white-0830", 8.5), ("white-noon", 12.0)] {
        if wanted(name) {
            both(name, &mut white_room(clock), &inside, &boxes);
        }
    }
    // From the back of the room toward its window: the room and the
    // morning outside it, in one view.
    if wanted("white-window") {
        let toward = FlyCamera::looking_at(Vec3::new(-8.0, 5.0, 4.0), Vec3::new(10.0, 4.0, -1.0));
        both(
            "white-window",
            &mut white_room(8.5),
            &toward,
            &[
                ("window wall", (20, 60), (140, 200)),
                ("outside", (250, 110), (330, 150)),
            ],
        );
    }
    if wanted("white-night") {
        let mut world = white_room(22.0);
        ceiling_lamp(&mut world);
        both("white-night", &mut world, &inside, &boxes);
    }
    // Outside, the wall with the window in the morning sun: nothing
    // bounced inside shows on it.
    if wanted("white-outside") {
        let outside = FlyCamera::looking_at(Vec3::new(30.0, 6.0, -14.0), Vec3::new(10.0, 4.0, 0.0));
        both(
            "white-outside",
            &mut white_room(8.5),
            &outside,
            &[("wall", (100, 80), (380, 220))],
        );
    }
    // A hall 8 wide and 40 long with one window at its east end, seen
    // from its west end.
    if wanted("hall") {
        let mut world = hall();
        // From 26 units down it, within the near field's 32 units round the
        // camera: from further the window is outside the field, and the
        // hall isn't lit this way.
        let camera = FlyCamera::looking_at(Vec3::new(-6.0, 5.0, 0.0), Vec3::new(20.0, 3.0, 0.0));
        both(
            "hall",
            &mut world,
            &camera,
            &[
                ("near walls", (0, 60), (80, 220)),
                ("middle", (160, 100), (320, 180)),
            ],
        );
    }
    // Two rooms side by side, the east one with the window, a door
    // between them standing open; seen from the west one. Then shut.
    for (name, door) in [("two-open", true), ("two-closed", false)] {
        if !wanted(name) {
            continue;
        }
        let mut world = two_rooms(door);
        // From inside the west room by the door, looking across it: both
        // rooms and the window within the near field's 32 units.
        let camera = FlyCamera::looking_at(Vec3::new(-12.0, 5.0, 6.0), Vec3::new(-30.0, 3.0, -3.0));
        both(
            name,
            &mut world,
            &camera,
            &[
                ("far wall", (120, 80), (400, 220)),
                ("floor", (60, 230), (420, 268)),
            ],
        );
    }
    // The white room with no window: sealed.
    if wanted("sealed") {
        let mut world = sealed();
        both("sealed", &mut world, &inside, &boxes);
    }
}

#[test]
#[ignore = "diagnostic: the white room's bounce on the CPU"]
fn white_rooms_bounce_numbers() {
    let clock: f64 = std::env::var("AXCENITY_ROOMS_CLOCK")
        .ok()
        .and_then(|c| c.parse().ok())
        .unwrap_or(8.5);
    let mut world = match std::env::var("AXCENITY_ROOMS_SCENE").as_deref() {
        Ok("hall") => hall(),
        Ok("two-open") => two_rooms(true),
        Ok("two-closed") => two_rooms(false),
        Ok("sealed") => sealed(),
        _ => white_room(clock),
    };
    if std::env::var_os("AXCENITY_ROOMS_LAMP").is_some() {
        ceiling_lamp(&mut world);
    }
    let light = super::wall_marks_tests::filled_room_light(&world);
    drop(light);
}
