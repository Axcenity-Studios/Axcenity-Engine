//! Wet scenery stays dark: a soaked bark top and the ground round it,
//! under a canopy and in the open, against the same dry. Paul's Overgrown
//! Street in rain (2026-12-25): "everything is appearing white off in the
//! distance", the ground "almost looking like snow" and a fallen log that
//! "looks like plastic". Wet bark, earth and leaves reflected the open sky
//! under the trees, and rain laid smooth water over every level top.

use super::*;
use crate::Weather;

const W: u32 = 192;
const H: u32 = 108;

/// A dark bark slab (10 × 3 units, roughness 0.85) on wide dark earth
/// (0.95), seen from above and to the front under a pale overcast sky
/// and a weak sun, in `wetness` with `rain` falling, under a whole canopy
/// of crowns or none (the weather field's channel 1).
fn bark_on_earth(wetness: f32, rain: f32, canopy: f32) -> DrawList {
    let block = |size: Vec3, position: Vec3, color: [f32; 3], roughness: f32| DrawItem {
        transform: Mat4::from_scale_rotation_translation(size, glam::Quat::IDENTITY, position),
        material: Material {
            base_color: color,
            roughness,
            ..Material::default()
        },
        ..item(Shape::Block, Vec3::ZERO, 1.0)
    };
    let mut list = list_of(vec![
        block(
            Vec3::new(200.0, 1.0, 200.0),
            Vec3::new(0.0, -0.5, 0.0),
            [0.09, 0.075, 0.05],
            0.95,
        ),
        block(
            Vec3::new(10.0, 1.0, 3.0),
            Vec3::new(0.0, 0.5, 0.0),
            [0.10, 0.07, 0.045],
            0.85,
        ),
    ]);
    list.sky = Sky {
        top_color: [0.55, 0.58, 0.62],
        horizon_color: [0.75, 0.77, 0.8],
        ground_color: [0.1; 3],
        environment_intensity: 1.0,
        image: None,
        ..Sky::default()
    };
    list.camera = Camera {
        position: Vec3::new(0.0, 2.6, 7.0),
        look_at: Vec3::new(0.0, 0.6, 0.0),
        fov_y_degrees: 60.0,
    };
    list.sun.direction = Vec3::new(0.4, 0.5, -0.6).normalize();
    list.sun.intensity = 1.0;
    list.ambient.intensity = 0.05;
    list.weather = Weather {
        wetness,
        rain,
        snow: 0.0,
        ..Weather::default()
    };
    let size = 64u32;
    let cells = (0..size * size)
        .map(|_| [-1.0e9, canopy * 0.45, 0.0, 0.0])
        .collect();
    list.weather_field = Some(std::sync::Arc::new(crate::WeatherField {
        origin: [-32.0, -32.0],
        cell_size: 1.0,
        size,
        cells,
        prints: None,
        far: None,
        shelter: None,
    }));
    list
}

/// The mean brightness of the slab's top and of the earth before it.
fn top_and_ground(renderer: &mut TextureRenderer, list: &DrawList) -> (f32, f32) {
    renderer.render(list).unwrap();
    renderer.render(list).unwrap();
    let pixels = renderer.read_pixels();
    let mean = |x: (u32, u32), y: (u32, u32)| {
        let mut sum = 0.0;
        let mut count = 0.0;
        for row in y.0..y.1 {
            for column in x.0..x.1 {
                let p = &pixels[((row * W + column) * 4) as usize..];
                sum += (p[0] as f32 + p[1] as f32 + p[2] as f32) / 3.0;
                count += 1.0;
            }
        }
        sum / count
    };
    (
        mean((W * 3 / 10, W * 7 / 10), (H * 40 / 100, H * 48 / 100)),
        mean((W / 10, W * 9 / 10), (H * 80 / 100, H * 95 / 100)),
    )
}

#[test]
fn soaked_bark_and_earth_stay_dark_under_crowns_and_hold_no_sheet_of_sky_in_the_open() {
    let Some((device, queue)) = test_device() else {
        eprintln!("skipped: no graphics adapter on this machine");
        return;
    };
    let mut renderer = TextureRenderer::new(&device, &queue, W, H);
    renderer.set_graphics(&GraphicsSettings {
        screen_space_reflections: Some(false),
        ..msaa_default()
    });
    let (dry_top, dry_ground) = top_and_ground(&mut renderer, &bark_on_earth(0.0, 0.0, 1.0));
    let (damp_top, damp_ground) = top_and_ground(&mut renderer, &bark_on_earth(0.5, 0.0, 1.0));
    let (soaked_top, soaked_ground) = top_and_ground(&mut renderer, &bark_on_earth(1.0, 1.0, 1.0));
    let (open_top, _) = top_and_ground(&mut renderer, &bark_on_earth(1.0, 1.0, 0.0));
    eprintln!(
        "under crowns: top {dry_top:.1} dry, {damp_top:.1} damp, {soaked_top:.1} soaked; \
         ground {dry_ground:.1}, {damp_ground:.1}, {soaked_ground:.1}; soaked top in the open {open_top:.1}"
    );
    // Under the crowns the sky the wet surfaces mirror is mostly their
    // shade: damp, bark and earth are darker than dry (before 2026-12-25
    // the damp top was 1.3 times as bright, the soaked 1.44).
    assert!(damp_top <= dry_top, "damp bark {damp_top}, dry {dry_top}");
    assert!(
        damp_ground <= dry_ground,
        "damp earth {damp_ground}, dry {dry_ground}"
    );
    assert!(
        soaked_ground <= dry_ground,
        "soaked earth {soaked_ground}, dry {dry_ground}"
    );
    assert!(
        soaked_top < 1.2 * dry_top,
        "soaked bark {soaked_top}, dry {dry_top}: a sheet of the open sky under the trees"
    );
    // In the open a coarse top holds no mirror of puddles and smooth water
    // (2.7 times as bright as dry before).
    assert!(
        open_top < OPEN_MOST * dry_top,
        "soaked bark in the open {open_top}, dry {dry_top}"
    );
}

/// How much brighter than dry a soaked coarse top in the open may be: its
/// film still mirrors the bright overcast at a slant.
const OPEN_MOST: f32 = 2.2;

/// Overgrown Street's clouds (Cover 0.8, Density 0.28), closed over as the
/// scene closes them while rain falls (`Clouds::under_falling`).
fn street_clouds(rain: f32) -> crate::Clouds {
    crate::Clouds {
        cover: 0.8,
        density: 0.28,
        color: [1.0; 3],
        wind: Vec3::ZERO,
    }
    .under_falling(rain)
}

/// A wide asphalt terrain (dark grey, roughness 0.9) in the open, level,
/// with no hollows (so no puddles stand in it), under the street's clouds,
/// seen from `eye` toward a point 30 units ahead.
fn open_road(wetness: f32, rain: f32, eye: Vec3) -> DrawList {
    let layers = std::sync::Arc::new(crate::TerrainLayers {
        id: 48,
        key: 48,
        layers: vec![crate::TerrainLayer {
            color: [0.11, 0.11, 0.115],
            roughness: 0.9,
            ..terrain::tests::layer()
        }],
        view: crate::TerrainView::Shaded,
        height_range: [0.0, 1.0],
        grid_origin: [-50.0, -50.0],
        grid_cell: [100.0, 100.0],
        on_mesh: false,
        aging: Vec::new(),
        shore: None,
    });
    let mut list = list_of(vec![DrawItem {
        shape: Shape::Mesh(std::sync::Arc::new(super::Ground)),
        transform: Mat4::from_scale(Vec3::new(5.0, 1.0, 5.0)),
        material: Material {
            terrain: Some(crate::TerrainSurface {
                layers,
                weights: [
                    std::sync::Arc::new(super::Weights(4800, [255, 0, 0, 0])),
                    std::sync::Arc::new(super::Weights(4801, [0; 4])),
                ],
                ground: None,
            }),
            ..Material::default()
        },
        uv_tile: 0.0,
        casts_shadow: false,
        ..item(Shape::Block, Vec3::ZERO, 1.0)
    }]);
    street_light(&mut list, wetness, rain, 0.0);
    list.camera = Camera {
        position: eye,
        look_at: Vec3::new(0.0, 0.0, -30.0),
        fov_y_degrees: 50.0,
    };
    list
}

/// The street's sky, sun, clouds and weather on `list`, under `canopy`.
fn street_light(list: &mut DrawList, wetness: f32, rain: f32, canopy: f32) {
    list.sky = Sky {
        top_color: [0.55, 0.58, 0.62],
        horizon_color: [0.75, 0.77, 0.8],
        ground_color: [0.1; 3],
        environment_intensity: 1.0,
        image: None,
        ..Sky::default()
    };
    list.clouds = street_clouds(rain);
    list.sun.direction = Vec3::new(0.4, 0.5, -0.6).normalize();
    list.sun.intensity = 1.0;
    list.ambient.intensity = 0.05;
    list.weather = Weather {
        wetness,
        rain,
        snow: 0.0,
        ..Weather::default()
    };
    let size = 64u32;
    let cells = (0..size * size)
        .map(|_| [-1.0e9, canopy * 0.45, 0.0, 0.0])
        .collect();
    list.weather_field = Some(std::sync::Arc::new(crate::WeatherField {
        origin: [-32.0, -32.0],
        cell_size: 1.0,
        size,
        cells,
        prints: None,
        // Level ground, no hollows: the far field (where the ground's
        // hollows are read) says so.
        far: Some(crate::WeatherFar {
            origin: [-128.0, -128.0],
            cell_size: 2.0,
            size: 128,
            cells: std::sync::Arc::new(vec![[-1.0e9, canopy * 0.45, 0.0, 0.0]; 128 * 128]),
            key: 3,
            version: 1,
        }),
        shelter: None,
    }));
}

/// Planks of weathered wood (roughness 0.75, `Material::WoodPlanks`' own)
/// on dark earth, under the street's clouds and `canopy`, seen at a slant.
fn planks(wetness: f32, rain: f32, canopy: f32) -> DrawList {
    let mut list = bark_on_earth(wetness, rain, canopy);
    list.items[1].material.base_color = [0.34, 0.25, 0.16];
    list.items[1].material.roughness = 0.75;
    street_light(&mut list, wetness, rain, canopy);
    list
}

/// Mean luma and saturation (max - min over max) of the pixels in the
/// box, in fractions of the frame.
fn luma_and_saturation(pixels: &[u8], x: (f32, f32), y: (f32, f32)) -> (f32, f32) {
    let (mut luma, mut saturation, mut count) = (0.0, 0.0, 0.0);
    for row in (y.0 * H as f32) as u32..(y.1 * H as f32) as u32 {
        for column in (x.0 * W as f32) as u32..(x.1 * W as f32) as u32 {
            let p = &pixels[((row * W + column) * 4) as usize..];
            let (r, g, b) = (p[0] as f32, p[1] as f32, p[2] as f32);
            luma += 0.2126 * r + 0.7152 * g + 0.0722 * b;
            let high = r.max(g).max(b);
            saturation += if high > 0.0 {
                (high - r.min(g).min(b)) / high
            } else {
                0.0
            };
            count += 1.0;
        }
    }
    (luma / count, saturation / count)
}

/// `bark_on_earth` in the street's light under a whole canopy, with a roof
/// of leaves high over it that casts the sun's shadow, as a forest's crowns
/// do: in Paul's forest the sun barely reaches the floor, which is lit by
/// the sky through the crowns.
fn forest_floor(wetness: f32, rain: f32) -> DrawList {
    let mut list = bark_on_earth(wetness, rain, 1.0);
    street_light(&mut list, wetness, rain, 1.0);
    let mut roof = list.items[0].clone();
    roof.transform = Mat4::from_scale_rotation_translation(
        Vec3::new(300.0, 0.5, 300.0),
        glam::Quat::IDENTITY,
        Vec3::new(0.0, 25.0, 0.0),
    );
    list.items.push(roof);
    list
}

/// Renders `list` (twice, so the frame has settled) and gives the mean
/// luma and saturation of the box `x`, `y` (fractions of the frame).
fn shoot(
    renderer: &mut TextureRenderer,
    list: &DrawList,
    x: (f32, f32),
    y: (f32, f32),
) -> (f32, f32) {
    renderer.render(list).unwrap();
    renderer.render(list).unwrap();
    luma_and_saturation(&renderer.read_pixels(), x, y)
}

/// Where the slab's top and the earth before it are in the frame.
const TOP: ((f32, f32), (f32, f32)) = ((0.3, 0.7), (0.40, 0.48));
const EARTH: ((f32, f32), (f32, f32)) = ((0.1, 0.9), (0.80, 0.95));

#[test]
fn rain_darkens_the_forest_floor_a_little_and_not_to_black() {
    let Some((device, queue)) = test_device() else {
        eprintln!("skipped: no graphics adapter on this machine");
        return;
    };
    let mut renderer = TextureRenderer::new(&device, &queue, W, H);
    renderer.set_graphics(&GraphicsSettings {
        screen_space_reflections: Some(false),
        ..msaa_default()
    });
    let (dry, wet) = (forest_floor(0.0, 0.0), forest_floor(1.0, 1.0));
    let (dry_top, _) = shoot(&mut renderer, &dry, TOP.0, TOP.1);
    let (wet_top, _) = shoot(&mut renderer, &wet, TOP.0, TOP.1);
    let (dry_earth, _) = shoot(&mut renderer, &dry, EARTH.0, EARTH.1);
    let (wet_earth, _) = shoot(&mut renderer, &wet, EARTH.0, EARTH.1);
    eprintln!(
        "bark {dry_top:.1} dry, {wet_top:.1} wet; earth {dry_earth:.1} dry, {wet_earth:.1} wet"
    );
    // Darker wet, but not by much. In the street's rain (2026-12-25, round
    // 2) the wet forest was 0.57 as bright as dry: earth darkened to 0.45
    // of its color, the clouds rain fell from dimming the sky's light and
    // the crowns hiding 0.9 of the sky it mirrored (here the earth was 0.64
    // as bright as dry, and the bark's top, under smooth water, brighter).
    for (what, dry, wet) in [("bark", dry_top, wet_top), ("earth", dry_earth, wet_earth)] {
        assert!(wet < dry, "{what}: {wet} wet, {dry} dry");
        assert!(
            wet > FOREST_WET_LEAST * dry,
            "{what}: {wet} wet, {dry} dry: too dark"
        );
    }
}

/// How bright the soaked forest floor is at least, against dry (Paul's
/// brief and the coordinator's: wet about 0.75 to 0.85 as bright as dry).
const FOREST_WET_LEAST: f32 = 0.72;

#[test]
fn wet_wood_and_a_damp_road_in_the_open_are_darker_and_no_grey_sheen() {
    let Some((device, queue)) = test_device() else {
        eprintln!("skipped: no graphics adapter on this machine");
        return;
    };
    let mut renderer = TextureRenderer::new(&device, &queue, W, H);
    renderer.set_graphics(&GraphicsSettings {
        screen_space_reflections: Some(false),
        ..msaa_default()
    });
    // Weathered planks (`WoodPlanks`' roughness) in the open: before
    // (2026-12-25, round 2) soaked they were 1.7 times as bright as dry and
    // nearly grey (0.04 saturation against 0.27): noise puddles and smooth
    // water over their tops mirrored the overcast.
    let (dry, dry_colour) = shoot(&mut renderer, &planks(0.0, 0.0, 0.0), TOP.0, TOP.1);
    let (wet, wet_colour) = shoot(&mut renderer, &planks(1.0, 1.0, 0.0), TOP.0, TOP.1);
    eprintln!("planks {dry:.1} ({dry_colour:.2}) dry, {wet:.1} ({wet_colour:.2}) wet");
    assert!(wet < dry, "planks: {wet} wet, {dry} dry");
    assert!(
        wet_colour > 0.9 * dry_colour,
        "planks: saturation {wet_colour} wet, {dry_colour} dry"
    );
    // A level asphalt road with no hollows (so no puddles): damp, it's
    // darker than dry at a slant and from high up (2.4 times as bright at
    // the slant before, with noise puddles; 1.06 without them).
    let road = ((0.2, 0.8), (0.6, 0.95));
    for (view, eye) in [
        ("slant", Vec3::new(0.0, 3.0, 0.0)),
        ("high", Vec3::new(0.0, 30.0, 0.0)),
    ] {
        let (dry, _) = shoot(&mut renderer, &open_road(0.0, 0.0, eye), road.0, road.1);
        let (wet, _) = shoot(&mut renderer, &open_road(1.0, 1.0, eye), road.0, road.1);
        eprintln!("road {view}: {dry:.1} dry, {wet:.1} wet");
        assert!(wet < dry, "road {view}: {wet} wet, {dry} dry");
    }
}

/// `open_road` 800 units square, seen from 80 units up as Overgrown
/// Street's high camera sees its road, with a far field (where the
/// ground's hollows are known, all level) as wide as the scene's (192
/// cells of 2 units): past about 100 units its hollows hand over to noise
/// patches (`weather_hollows`), as on the street.
fn road_from_high(wetness: f32, rain: f32) -> DrawList {
    let mut list = open_road(wetness, rain, Vec3::new(0.0, 80.0, 0.0));
    list.items[0].transform = Mat4::from_scale(Vec3::new(40.0, 1.0, 40.0));
    list.camera = Camera {
        position: Vec3::new(0.0, 80.0, 0.0),
        look_at: Vec3::new(0.0, 0.0, -120.0),
        fov_y_degrees: 40.0,
    };
    let field = list.weather_field.as_ref().unwrap();
    let mut field = (**field).clone();
    field.far = Some(crate::WeatherFar {
        origin: [-192.0, -192.0],
        cell_size: 2.0,
        size: 192,
        cells: std::sync::Arc::new(vec![[-1.0e9, 0.0, 0.0, 0.0]; 192 * 192]),
        key: 4,
        version: 1,
    });
    list.weather_field = Some(std::sync::Arc::new(field));
    list
}

#[test]
fn a_soaked_road_far_off_is_no_sheet_of_sky() {
    let Some((device, queue)) = test_device() else {
        eprintln!("skipped: no graphics adapter on this machine");
        return;
    };
    let mut renderer = TextureRenderer::new(&device, &queue, W, H);
    renderer.set_graphics(&GraphicsSettings {
        screen_space_reflections: Some(false),
        ..msaa_default()
    });
    let mut frame = |list: &DrawList| {
        renderer.render(list).unwrap();
        renderer.render(list).unwrap();
        renderer.read_pixels()
    };
    let dry = frame(&road_from_high(0.0, 0.0));
    let wet = frame(&road_from_high(1.0, 1.0));
    // The top fifth of the frame is the road 200 to 300 units off, past
    // its hollows; the bottom fifth some 60 to 80 off, where they're known.
    let (far, near) = (((0.1, 0.9), (0.0, 0.2)), ((0.1, 0.9), (0.8, 1.0)));
    let (dry_far, _) = luma_and_saturation(&dry, far.0, far.1);
    let (wet_far, _) = luma_and_saturation(&wet, far.0, far.1);
    let (wet_near, _) = luma_and_saturation(&wet, near.0, near.1);
    eprintln!("far road {dry_far:.1} dry, {wet_far:.1} wet; near road {wet_near:.1} wet");
    // Until 2026-12-25 (round 4) the far road was twice as bright soaked
    // as dry (54.7 against 26.6 here; 101 against 64 on Paul's street),
    // noise puddles over 0.4 of it and smooth water over half the rest,
    // where the road nearer held none in its level hollows.
    assert!(
        wet_far < 1.1 * dry_far,
        "far road {wet_far} wet, {dry_far} dry"
    );
    assert!(
        wet_far < 1.15 * wet_near,
        "far road {wet_far}, near road {wet_near}, wet"
    );
}
