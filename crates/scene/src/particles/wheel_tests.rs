//! What cars' wheels throw up off the ground (Paul's showcase review,
//! 2026-12-20).

use axcenity_core::{ClassName, EnumItem, InstanceId, Material, Value, Vector3, World};

use super::wheels::{Thrown, thrown_by};
use super::{Particles, SurfaceHit};
use axcenity_core::sound::footsteps::Surface;

const FRAME: f32 = 1.0 / 60.0;

fn set(world: &mut World, id: InstanceId, name: &str, value: Value) {
    world.set_property(id, name, value).unwrap();
}

/// A world with a ground of `material` at y = 0, a wheel of radius 1 on it
/// at x = 0, and a Weather `wetness` wet and with `snow` units lying.
fn road(material: Material, wetness: f64, snow: f64) -> (World, InstanceId, InstanceId) {
    let mut world = World::new();
    let weather = world.create(ClassName::Weather).unwrap();
    world.set_parent(weather, Some(world.lighting())).unwrap();
    let none = Value::EnumItem(EnumItem {
        enum_name: "Precipitation".to_owned(),
        item: "None".to_owned(),
    });
    set(&mut world, weather, "Precipitation", none);
    set(&mut world, weather, "Wetness", Value::Number(wetness));
    set(
        &mut world,
        weather,
        "SnowCover",
        Value::Number(if snow > 0.0 { 1.0 } else { 0.0 }),
    );
    set(&mut world, weather, "SnowThickness", Value::Number(snow));
    set(&mut world, weather, "TransitionTime", Value::Number(0.0));
    let ground = world.create(ClassName::Part).unwrap();
    world.set_parent(ground, Some(world.workspace())).unwrap();
    set(
        &mut world,
        ground,
        "Size",
        Value::Vector3(Vector3::new(400.0, 1.0, 400.0)),
    );
    set(
        &mut world,
        ground,
        "Position",
        Value::Vector3(Vector3::new(0.0, -0.5, 0.0)),
    );
    set(&mut world, ground, "Material", Value::Material(material));
    let chassis = world.create(ClassName::Part).unwrap();
    world.set_parent(chassis, Some(world.workspace())).unwrap();
    let wheel_part = world.create(ClassName::Part).unwrap();
    world
        .set_parent(wheel_part, Some(world.workspace()))
        .unwrap();
    set(
        &mut world,
        wheel_part,
        "Position",
        Value::Vector3(Vector3::new(0.0, 1.0, 0.0)),
    );
    set(&mut world, wheel_part, "CanCollide", Value::Bool(false));
    let wheel = world.create(ClassName::VehicleWheel).unwrap();
    world.set_parent(wheel, Some(chassis)).unwrap();
    set(
        &mut world,
        wheel,
        "WheelPart",
        Value::Instance(Some(wheel_part)),
    );
    set(&mut world, wheel, "Radius", Value::Number(1.0));
    (world, wheel_part, ground)
}

/// Rolls the wheel along X at `speed` for `frames` frames against level
/// ground at y = 0 that is `ground`, and gives how many grains are out.
fn roll(
    world: &mut World,
    wheel: InstanceId,
    ground: InstanceId,
    speed: f32,
    frames: usize,
) -> Particles {
    let mut particles = Particles::new();
    let mut surfaces = move |_: Option<InstanceId>, paths: &[(Vector3, Vector3)]| {
        paths
            .iter()
            .map(|&(from, to)| {
                (from.y >= 0.0 && to.y <= 0.0).then(|| SurfaceHit {
                    position: Vector3::new(from.x, 0.0, from.z),
                    normal: Vector3::new(0.0, 1.0, 0.0),
                    plant: None,
                    part: Some(ground),
                })
            })
            .collect()
    };
    for frame in 0..frames {
        let x = speed * FRAME * frame as f32;
        set(
            world,
            wheel,
            "Position",
            Value::Vector3(Vector3::new(x, 1.0, 0.0)),
        );
        particles.update_against(world, FRAME, &mut surfaces);
    }
    particles
}

#[test]
fn what_a_wheel_throws_up_goes_by_the_ground_and_the_weather() {
    assert_eq!(thrown_by(Surface::Sand, 0.0, 0.0), Some(Thrown::Dust));
    assert_eq!(thrown_by(Surface::Dirt, 0.0, 0.0), Some(Thrown::Dust));
    assert_eq!(thrown_by(Surface::Grass, 0.0, 0.0), Some(Thrown::Bits));
    assert_eq!(thrown_by(Surface::Concrete, 0.0, 0.0), None);
    assert_eq!(thrown_by(Surface::Wood, 0.0, 0.0), None);
    assert_eq!(thrown_by(Surface::Concrete, 0.8, 0.0), Some(Thrown::Spray));
    assert_eq!(thrown_by(Surface::Dirt, 0.8, 0.0), Some(Thrown::Mud));
    assert_eq!(thrown_by(Surface::Concrete, 0.0, 0.5), Some(Thrown::Powder));
    assert_eq!(thrown_by(Surface::Snow, 0.0, 0.0), Some(Thrown::Powder));
}

#[test]
fn a_wheel_rolling_fast_over_sand_raises_a_cloud_behind_it() {
    let (mut world, wheel, ground) = road(Material::Sand, 0.0, 0.0);
    let particles = roll(&mut world, wheel, ground, 25.0, 60);
    let grains = particles.wheels.count();
    assert!(grains > 8, "{grains}");
    let sprites: Vec<_> = particles.wheels.sprites().collect();
    let end = 25.0 * FRAME * 59.0;
    for sprite in &sprites {
        let p = sprite.position;
        assert!(p.x < end + 1.0, "behind the wheel, not ahead of it: {p:?}");
        assert!(p.y > -0.1 && p.y < 6.0, "near the ground: {p:?}");
        // Sandy.
        assert!(sprite.color[0] > sprite.color[2], "{:?}", sprite.color);
    }
}

#[test]
fn a_dry_road_and_a_slow_wheel_throw_up_nothing() {
    let (mut world, wheel, ground) = road(Material::Concrete, 0.0, 0.0);
    assert_eq!(roll(&mut world, wheel, ground, 25.0, 60).count(), 0);
    let (mut world, wheel, ground) = road(Material::Sand, 0.0, 0.0);
    assert_eq!(roll(&mut world, wheel, ground, 1.5, 60).count(), 0);
}

#[test]
fn a_wet_road_throws_up_spray_and_lying_snow_throws_up_powder() {
    let (mut world, wheel, ground) = road(Material::Concrete, 0.9, 0.0);
    let wet = roll(&mut world, wheel, ground, 25.0, 60);
    assert!(wet.count() > 8, "{}", wet.count());
    let (mut world, wheel, ground) = road(Material::Concrete, 0.0, 0.4);
    let snowy = roll(&mut world, wheel, ground, 25.0, 60);
    assert!(snowy.count() > 8, "{}", snowy.count());
    for sprite in snowy.wheels.sprites() {
        assert!(
            sprite.color.iter().all(|&c| c > 0.9),
            "white: {:?}",
            sprite.color
        );
    }
}

#[test]
fn wheels_throw_nothing_while_a_world_is_edited() {
    let (mut world, wheel, ground) = road(Material::Sand, 0.0, 0.0);
    let mut particles = roll(&mut world, wheel, ground, 25.0, 30);
    assert!(particles.count() > 0);
    particles.set_splashes(false);
    assert_eq!(particles.count(), 0);
}

#[test]
fn a_wheel_racing_over_sand_raises_a_thick_tall_cloud() {
    // Seen on the showcase's round 5 shoot: a truck at 35 to 40 units a
    // second off the Desert road threw up only a thin pale haze.
    let (mut world, wheel, ground) = road(Material::Sand, 0.0, 0.0);
    let particles = roll(&mut world, wheel, ground, 38.0, 90);
    let sprites: Vec<_> = particles.wheels.sprites().collect();
    // How much of a view it fills: each puff's area times how solid it is.
    let cover: f32 = sprites.iter().map(|s| s.size * s.size * s.opacity).sum();
    let top = sprites
        .iter()
        .map(|s| s.position.y + s.size / 2.0)
        .fold(0.0, f32::max);
    // Where most of it is: the height of its middle, by how much each
    // puff covers.
    let middle = sprites
        .iter()
        .map(|s| s.position.y * s.size * s.size * s.opacity)
        .sum::<f32>()
        / cover.max(1e-6);
    // Before 2026-12-20: cover about 30, top about 3.4 units; on that
    // day's first fix (still "a light tan haze low behind the wheels" on
    // the re-shoot) cover 350, top 6.8, its middle 2.1 units up.
    assert!(cover > 700.0, "a thick cloud: {cover}");
    assert!(top > 8.0, "taller than the truck: {top}");
    assert!(middle > 3.0, "billowing up, not lying low: {middle}");
}

/// How much of a view the puffs within 25 units behind `at_x` (the wheel)
/// fill: what a camera chasing the car sees of its cloud.
fn near_cover(particles: &Particles, at_x: f32) -> f32 {
    particles
        .wheels
        .sprites()
        .filter(|s| s.position.x > at_x - 25.0 && s.position.x < at_x + 2.0)
        .map(|s| s.size * s.size * s.opacity)
        .sum()
}

/// The showcase's round 5 re-shoot (2026-12-21): at 35 to 49 units a
/// second, from the seated camera, the cloud was thin while the truck drove
/// and thick only once it stopped. The puffs were left behind at nearly
/// the truck's speed (they kept 0.12 of it) and swelled late, so they went
/// past a chasing camera while still small. Now the wake drags them along
/// and they swell at once.
#[test]
fn the_cloud_close_behind_a_racing_wheel_is_thick() {
    for (speed, before) in [(35.0f32, 288.0), (49.0, 192.0)] {
        let (mut world, wheel, ground) = road(Material::Sand, 0.0, 0.0);
        let particles = roll(&mut world, wheel, ground, speed, 180);
        let cover = near_cover(&particles, speed * FRAME * 179.0);
        assert!(
            cover > 600.0,
            "at {speed} units a second: {cover} (before: {before})"
        );
    }
}

/// How much of a chasing camera's view (12 units behind the wheel and 5
/// up, looking ahead, 35° round its middle) the puffs fill: each one's
/// size over its distance, squared, times how solid it is. About 1 is a
/// thin haze over the view; several is a cloud the car is seen through.
fn chase_view(particles: &Particles, at_x: f32) -> f32 {
    let eye = axcenity_render::glam::Vec3::new(at_x - 12.0, 5.0, 0.0);
    particles
        .wheels
        .sprites()
        .filter_map(|s| {
            let to = s.position - eye;
            let off = (to.y * to.y + to.z * to.z).sqrt() / to.x;
            (to.x > 0.5 && off <= 0.7).then(|| (s.size / to.length()).powi(2) * s.opacity)
        })
        .sum()
}

/// The PC re-shoot of the dust fix (2026-12-21, C2c_r9): from the seated
/// camera there was still only a light tan haze by the rear wheels. The
/// camera chases about 12 units behind them, and the puffs passed it in
/// half a second, still small. A chasing camera's view of one wheel's
/// cloud was about 0.8 to 1.1 at 35 and 49 units a second; now it is 5 to
/// 6: thicker puffs, more of them, swelling sooner and dragged along
/// longer by the wake.
#[test]
fn a_camera_chasing_a_racing_wheel_sees_a_cloud() {
    for (speed, before) in [(35.0f32, 0.81), (49.0, 1.06)] {
        let (mut world, wheel, ground) = road(Material::Sand, 0.0, 0.0);
        let particles = roll(&mut world, wheel, ground, speed, 180);
        let view = chase_view(&particles, speed * FRAME * 179.0);
        assert!(
            view > 3.5,
            "at {speed} units a second: {view} (before: {before})"
        );
    }
}
