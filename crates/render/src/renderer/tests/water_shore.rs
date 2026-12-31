//! Wet shores and murky water (biomes round 10): a terrain layer's
//! `shore_wetness` darkens and wets the ground by its height over the
//! terrain's water and tints it under it, with nothing changed while it's
//! off; water's turbidity and depth tint colour what's seen through it,
//! with nothing changed at 0; and a disturbance stirs calm water with
//! rings that are the same from frame to frame at the same time.

use std::sync::Arc;

use glam::{Mat4, Vec2, Vec3};

use super::*;
use crate::graphics::{AntiAliasing, Quality};
use crate::{ShoreField, Water, water_surface};

/// The frame size, square.
const SIZE: u32 = 96;

/// A field 400 units across seen from straight above, 250 up, at 60°:
/// about 290 units of it across the frame. The first of `layers` (grey,
/// fully rough) covers it, in a high sun. Its shore field (with `shore`)
/// has the ground `x / 50` units above the water: under it on the left, at
/// the waterline down the middle, two units above it at x = 100; its water
/// has waves of `surf` (0 still, 1 a terrain's default waves).
fn shore_ground(layers: Vec<crate::TerrainLayer>, shore: bool, key: u64) -> DrawList {
    surfed_ground(layers, shore, key, 0.0)
}

fn surfed_ground(layers: Vec<crate::TerrainLayer>, shore: bool, key: u64, surf: f32) -> DrawList {
    let field = shore.then(|| {
        Arc::new(ShoreField {
            key: key + 7,
            samples_x: 5,
            samples_z: 2,
            origin: [-200.0, -200.0],
            cell: [100.0, 400.0],
            reach: 50.0,
            samples: [-4.0, -2.0, 0.0, 2.0, 4.0]
                .iter()
                .cycle()
                .take(10)
                .map(|&above| [above, 0.0, surf])
                .collect(),
        })
    });
    let layers = Arc::new(crate::TerrainLayers {
        id: key,
        key,
        layers,
        view: crate::TerrainView::Shaded,
        height_range: [0.0, 1.0],
        grid_origin: [-200.0, -200.0],
        grid_cell: [400.0, 400.0],
        on_mesh: false,
        aging: Vec::new(),
        shore: field,
    });
    let mut list = list_of(vec![DrawItem {
        lod_bias: 1.0,
        shape: Shape::Mesh(Arc::new(Ground)),
        transform: Mat4::from_scale(Vec3::new(20.0, 1.0, 20.0)),
        material: Material {
            terrain: Some(crate::TerrainSurface {
                layers,
                weights: [
                    Arc::new(Weights(key + 1, [255, 0, 0, 0])),
                    Arc::new(Weights(key + 2, [0; 4])),
                ],
                ground: None,
            }),
            ..Material::default()
        },
        uv_tile: 0.0,
        casts_shadow: false,
        id: 0,
        cull_distance: 0.0,
        skin: None,
        sway: None,
        decal_role: Default::default(),
        weather: Default::default(),
    }]);
    list.camera = Camera {
        position: Vec3::new(0.0, 250.0, 0.0),
        look_at: Vec3::new(0.0, 0.0, -0.001),
        fov_y_degrees: 60.0,
    };
    // The sun off to one side, so the camera above isn't in the wet
    // ground's mirror of it.
    list.sun.direction = Vec3::new(0.6, 0.8, 0.0).normalize();
    list.ambient.intensity = 0.3;
    list.shadows.enabled = false;
    list
}

fn grey_layer(shore_wetness: f32, submerged_color: [f32; 3]) -> crate::TerrainLayer {
    crate::TerrainLayer {
        color: [0.55, 0.5, 0.42],
        roughness: 1.0,
        macro_variation: 0.0,
        shore_wetness,
        submerged_color,
        ..terrain::tests::layer()
    }
}

/// Where world `point` is drawn in a `SIZE`-square frame of `list`.
fn on_screen(list: &DrawList, point: Vec3) -> Vec2 {
    let clip = view_projection(list, 1.0) * point.extend(1.0);
    let ndc = clip.truncate() / clip.w;
    Vec2::new(ndc.x * 0.5 + 0.5, 0.5 - ndc.y * 0.5) * SIZE as f32
}

/// The mean colour of the column of the frame at world X `x` (rows 20 to
/// 76, so the noise of the band's edge averages out).
fn column(pixels: &[u8], list: &DrawList, x: f32) -> [f32; 3] {
    let at = on_screen(list, Vec3::new(x, 0.0, 0.0)).x as usize;
    let mut sum = [0.0f32; 3];
    let rows = 20..76usize;
    for y in rows.clone() {
        for (c, total) in sum.iter_mut().enumerate() {
            *total += f32::from(pixels[(y * SIZE as usize + at) * 4 + c]);
        }
    }
    sum.map(|total| total / rows.len() as f32)
}

/// The brightest pixel within 6 of where world point (`x`, 0, 0) is drawn.
fn brightest_near(pixels: &[u8], list: &DrawList, x: f32) -> [f32; 3] {
    let at = on_screen(list, Vec3::new(x, 0.0, 0.0));
    let mut best = [0.0f32; 3];
    for y in at.y as i32 - 6..=at.y as i32 + 6 {
        for x in at.x as i32 - 6..=at.x as i32 + 6 {
            let i = (y.clamp(0, SIZE as i32 - 1) as usize * SIZE as usize
                + x.clamp(0, SIZE as i32 - 1) as usize)
                * 4;
            let color = [0, 1, 2].map(|c| f32::from(pixels[i + c]));
            if sum(color) > sum(best) {
                best = color;
            }
        }
    }
    best
}

fn sum(color: [f32; 3]) -> f32 {
    color.iter().sum()
}

fn render(renderer: &mut TextureRenderer, list: &DrawList) -> Vec<u8> {
    renderer.render(list).unwrap();
    renderer.read_pixels()
}

#[test]
fn a_wet_shore_darkens_the_ground_by_its_water_and_tints_it_under() {
    let Some((device, queue)) = test_device() else {
        eprintln!("skipped: no graphics adapter on this machine");
        return;
    };
    let mut renderer = TextureRenderer::new(&device, &queue, SIZE, SIZE);

    // Off, a shore field changes nothing: no band, and no colour under water.
    let plain = shore_ground(vec![grey_layer(0.0, [1.0; 3])], false, 7100);
    let fielded = shore_ground(vec![grey_layer(0.0, [1.0; 3])], true, 7110);
    assert!(
        render(&mut renderer, &plain) == render(&mut renderer, &fielded),
        "a layer with no wet shore looks as it did"
    );

    let wet = shore_ground(vec![grey_layer(1.0, [0.6, 0.75, 0.4])], true, 7120);
    let pixels = render(&mut renderer, &wet);
    let dry = column(&pixels, &wet, 110.0);
    let damp = column(&pixels, &wet, 35.0);
    let shore = column(&pixels, &wet, 5.0);
    let under = column(&pixels, &wet, -100.0);
    eprintln!("dry {dry:?} damp {damp:?} shore {shore:?} under {under:?}");
    // Two units above the water it's as dry as without a field.
    let plain_pixels = render(&mut renderer, &plain);
    let plain_dry = column(&plain_pixels, &plain, 110.0);
    assert!(
        (sum(dry) - sum(plain_dry)).abs() < 6.0,
        "{dry:?} vs {plain_dry:?}"
    );
    // Darker toward the water: damp, then soaked at the waterline.
    assert!(sum(damp) < sum(dry) - 10.0, "{damp:?} vs {dry:?}");
    assert!(sum(shore) < sum(damp) - 10.0, "{shore:?} vs {damp:?}");
    // Under the water it takes its colour there: greener than it was.
    assert!(
        under[1] / under[0].max(1.0) > shore[1] / shore[0].max(1.0) + 0.1,
        "{under:?} vs {shore:?}"
    );

    // Ground with no shore of its own on a terrain with one is wet at the
    // waterline and under the water as the terrain's wettest layer is
    // (a bank's face or a patch of other ground doesn't stay dry and pale
    // beside the wet mud), but takes only a narrow band above it.
    let follows = shore_ground(
        vec![grey_layer(0.0, [1.0; 3]), grey_layer(1.0, [0.6, 0.75, 0.4])],
        true,
        7125,
    );
    let pixels = render(&mut renderer, &follows);
    let followed = column(&pixels, &follows, 0.0);
    let followed_damp = column(&pixels, &follows, 35.0);
    let followed_under = column(&pixels, &follows, -100.0);
    let plain_waterline = column(&plain_pixels, &plain, 0.0);
    let plain_damp = column(&plain_pixels, &plain, 35.0);
    eprintln!("follows: waterline {followed:?} at 0.7 {followed_damp:?} under {followed_under:?}");
    assert!(
        sum(followed) < sum(plain_waterline) - 20.0,
        "{followed:?} vs {plain_waterline:?}"
    );
    assert!(
        (sum(followed_damp) - sum(plain_damp)).abs() < 6.0,
        "{followed_damp:?} vs {plain_damp:?}"
    );
    assert!(
        (sum(followed_under) - sum(under)).abs() < 6.0,
        "{followed_under:?} vs {under:?}"
    );
}

#[test]
fn ground_under_the_water_does_not_shine_like_a_wet_shore() {
    let Some((device, queue)) = test_device() else {
        eprintln!("skipped: no graphics adapter on this machine");
        return;
    };
    let mut renderer = TextureRenderer::new(&device, &queue, SIZE, SIZE);
    // Seen low across the ground two units under the water, where a wet
    // film would mirror the sky.
    let mirrored = |mut list: DrawList| {
        list.camera = Camera {
            position: Vec3::new(-100.0, 30.0, 150.0),
            look_at: Vec3::new(-100.0, 0.0, 0.0),
            fov_y_degrees: 60.0,
        };
        list
    };
    let plain = mirrored(shore_ground(vec![grey_layer(0.0, [1.0; 3])], true, 7130));
    let wet = mirrored(shore_ground(vec![grey_layer(1.0, [1.0; 3])], true, 7140));
    let plain_under = brightest_near(&render(&mut renderer, &plain), &plain, -100.0);
    let wet_pixels = render(&mut renderer, &wet);
    let under = brightest_near(&wet_pixels, &wet, -100.0);
    let shore = column(&wet_pixels, &wet, 5.0);
    eprintln!("under {under:?} plain {plain_under:?} shore {shore:?}");
    // Under water the ground is soaked, so darker, and as rough as it was:
    // the water's surface shines, not the mud under it.
    assert!(
        sum(under) < sum(plain_under) - 10.0,
        "{under:?} vs {plain_under:?}"
    );
}

#[test]
fn the_swash_leaves_a_sheet_of_water_at_the_waterline_only_beside_waves() {
    let Some((device, queue)) = test_device() else {
        eprintln!("skipped: no graphics adapter on this machine");
        return;
    };
    let mut renderer = TextureRenderer::new(&device, &queue, SIZE, SIZE);
    // Seen low along the waterline, where a sheet of water mirrors the sky.
    let low = |mut list: DrawList| {
        list.camera = Camera {
            position: Vec3::new(10.0, 4.0, 40.0),
            look_at: Vec3::new(10.0, 0.0, 0.0),
            fov_y_degrees: 60.0,
        };
        list
    };
    let calm = low(surfed_ground(
        vec![grey_layer(1.0, [1.0; 3])],
        true,
        7150,
        0.0,
    ));
    let surfed = low(surfed_ground(
        vec![grey_layer(1.0, [1.0; 3])],
        true,
        7160,
        1.0,
    ));
    let calm_pixels = render(&mut renderer, &calm);
    let surfed_pixels = render(&mut renderer, &surfed);
    let calm_edge = brightest_near(&calm_pixels, &calm, 1.5);
    let sheet = brightest_near(&surfed_pixels, &surfed, 1.5);
    // Up the bank past the top of any swash (0.6 over the water, in the
    // damp band), it's the same.
    let calm_up = column(&calm_pixels, &calm, 30.0);
    let surfed_up = column(&surfed_pixels, &surfed, 30.0);
    eprintln!("sheet {sheet:?} calm {calm_edge:?}; up {surfed_up:?} {calm_up:?}");
    assert!(
        sum(sheet) > sum(calm_edge) + 15.0,
        "{sheet:?} vs {calm_edge:?}"
    );
    assert!(
        (sum(surfed_up) - sum(calm_up)).abs() < 6.0,
        "{surfed_up:?} vs {calm_up:?}"
    );
}

/// A pool: a white floor striped black every 2 units, `depth` under still
/// water 40 units square, seen from above at an angle, with `look`.
fn murky_pool(look: Water, depth: f32) -> DrawList {
    let block = |size: Vec3, position: Vec3, color: [f32; 3]| DrawItem {
        transform: Mat4::from_scale_rotation_translation(size, glam::Quat::IDENTITY, position),
        material: Material {
            base_color: color,
            ..Material::default()
        },
        ..item(Shape::Block, Vec3::ZERO, 1.0)
    };
    let mut items = vec![block(
        Vec3::new(40.0, 1.0, 40.0),
        Vec3::new(0.0, -depth - 0.5, 0.0),
        [1.0; 3],
    )];
    for stripe in -10..10 {
        items.push(block(
            Vec3::new(0.5, 0.02, 40.0),
            Vec3::new(stripe as f32 * 2.0, -depth, 0.0),
            [0.0; 3],
        ));
    }
    items.push(DrawItem {
        shape: Shape::Mesh(water_surface()),
        transform: Mat4::from_scale_rotation_translation(
            Vec3::new(40.0, 1.0, 40.0),
            glam::Quat::IDENTITY,
            Vec3::new(0.0, -0.5, 0.0),
        ),
        material: Material {
            base_color: [1.0; 3],
            water: Some(look),
            ..Material::default()
        },
        casts_shadow: false,
        ..item(Shape::Block, Vec3::ZERO, 1.0)
    });
    let mut list = list_of(items);
    list.camera = Camera {
        position: Vec3::new(0.0, 10.0, 12.0),
        look_at: Vec3::new(0.0, -1.0, 0.0),
        fov_y_degrees: 60.0,
    };
    list.sun.direction = Vec3::new(0.3, 1.0, 0.2).normalize();
    list.sun.intensity = 2.0;
    list.ambient.intensity = 0.4;
    list.shadows.enabled = false;
    list
}

fn still(deep_color: [f32; 3], clarity: f32) -> Water {
    Water {
        deep_color,
        clarity,
        wave_height: 0.0,
        foam: 0.0,
        ..Water::default()
    }
}

fn graphics() -> GraphicsSettings {
    GraphicsSettings {
        anti_aliasing: Some(AntiAliasing::Off),
        ..msaa_preset(Quality::Medium)
    }
}

/// A floor point between two stripes and one on a stripe, near the middle.
const BETWEEN: Vec3 = Vec3::new(-1.0, 0.0, 0.0);
const STRIPE: Vec3 = Vec3::new(0.0, 0.0, 0.0);

fn floor_pixels(renderer: &mut TextureRenderer, list: &DrawList, depth: f32) -> [[u8; 4]; 2] {
    let pixels = render(renderer, list);
    [BETWEEN, STRIPE].map(|point| {
        let at = on_screen(list, point - Vec3::Y * depth);
        let (x, y) = (at.x as usize, at.y as usize);
        pixels[(y * SIZE as usize + x) * 4..][..4]
            .try_into()
            .unwrap()
    })
}

fn level(pixel: [u8; 4]) -> i32 {
    pixel[..3].iter().map(|&c| i32::from(c)).sum()
}

#[test]
fn turbid_water_hides_the_floor_sooner_and_takes_its_silts_colour() {
    let Some((device, queue)) = test_device() else {
        eprintln!("skipped: no graphics adapter on this machine");
        return;
    };
    let mut renderer = TextureRenderer::new(&device, &queue, SIZE, SIZE);
    renderer.set_graphics(&graphics());
    let clear = still([0.02, 0.1, 0.12], 4.0);
    // At 0, what's held changes nothing, whatever its colour.
    let plain = render(&mut renderer, &murky_pool(clear, 1.0));
    let recoloured = render(
        &mut renderer,
        &murky_pool(
            Water {
                turbidity_color: [0.9, 0.1, 0.1],
                ..clear
            },
            1.0,
        ),
    );
    assert!(plain == recoloured, "no turbidity, no change");

    let [between, stripe] = floor_pixels(&mut renderer, &murky_pool(clear, 1.0), 1.0);
    let silty = Water {
        turbidity: 1.0,
        turbidity_color: [0.5, 0.4, 0.25],
        ..clear
    };
    let [murky_between, murky_stripe] = floor_pixels(&mut renderer, &murky_pool(silty, 1.0), 1.0);
    eprintln!("clear {between:?}/{stripe:?}, silty {murky_between:?}/{murky_stripe:?}");
    // Through a unit of clear water the stripes show; through silt they're lost.
    assert!(
        level(between) > level(stripe) + 120,
        "{between:?} {stripe:?}"
    );
    assert!(
        (level(murky_between) - level(murky_stripe)).abs() < 40,
        "{murky_between:?} {murky_stripe:?}"
    );
    // And it's the silt's colour: warmer than the clear water's blue-green.
    assert!(
        murky_between[0] > murky_between[2] + 10,
        "silty water is brown: {murky_between:?}"
    );
}

#[test]
fn a_depth_tint_turns_what_is_under_the_waters_colour_as_it_deepens() {
    let Some((device, queue)) = test_device() else {
        eprintln!("skipped: no graphics adapter on this machine");
        return;
    };
    let mut renderer = TextureRenderer::new(&device, &queue, SIZE, SIZE);
    renderer.set_graphics(&graphics());
    // Peat water: amber-brown.
    let peat = still([0.2, 0.09, 0.02], 2.0);
    let warmth = |pixel: [u8; 4]| f32::from(pixel[0]) / f32::from(pixel[2]).max(1.0);
    let [untinted, _] = floor_pixels(&mut renderer, &murky_pool(peat, 1.5), 1.5);
    let [tinted, _] = floor_pixels(
        &mut renderer,
        &murky_pool(
            Water {
                depth_tint: 1.0,
                ..peat
            },
            1.5,
        ),
        1.5,
    );
    eprintln!("untinted {untinted:?}, tinted {tinted:?}");
    // The white floor through it goes amber: the blue is soaked up first.
    assert!(
        warmth(tinted) > warmth(untinted) * 1.3,
        "{untinted:?} -> {tinted:?}"
    );
    // On average no darker than without the tint (the rate's kept).
    assert!(
        level(tinted) > level(untinted) * 2 / 3,
        "{untinted:?} -> {tinted:?}"
    );
}

#[test]
fn a_disturbance_stirs_calm_water_with_rings_the_same_at_the_same_time() {
    let Some((device, queue)) = test_device() else {
        eprintln!("skipped: no graphics adapter on this machine");
        return;
    };
    // Rings of ripples 0.16 units long fade out where a pixel spans more
    // than about a twentieth of that, as in a game some metres off, so
    // this frame is finer than the others: at 96 pixels the stirs faded
    // away and none showed (the PC run, 2026-12-24).
    const STIR_SIZE: u32 = 640;
    let mut renderer = TextureRenderer::new(&device, &queue, STIR_SIZE, STIR_SIZE);
    renderer.set_graphics(&graphics());
    let calm = still([0.02, 0.1, 0.12], 4.0);
    let at = |renderer: &mut TextureRenderer, look: Water, time: f32| {
        let mut list = murky_pool(look, 1.0);
        // A finely striped floor under it, which the rings bend as they
        // pass: the pool's own stripes are 2 units apart, and a ring moves
        // what's seen through it by a few hundredths of a unit.
        for stripe in -40..40 {
            list.items.push(DrawItem {
                transform: Mat4::from_scale_rotation_translation(
                    Vec3::new(0.08, 0.02, 40.0),
                    glam::Quat::IDENTITY,
                    Vec3::new(stripe as f32 * 0.2 + 0.1, -0.99, 0.0),
                ),
                material: Material {
                    base_color: [0.0; 3],
                    ..Material::default()
                },
                ..item(Shape::Block, Vec3::ZERO, 1.0)
            });
        }
        // Close over it, so rings a few units across are many pixels wide.
        list.camera = Camera {
            position: Vec3::new(0.0, 4.0, 4.0),
            look_at: Vec3::new(0.0, 0.0, 0.0),
            fov_y_degrees: 60.0,
        };
        list.time = time;
        render(renderer, &list)
    };
    let quiet = at(&mut renderer, calm, 3.0);
    assert!(
        quiet == at(&mut renderer, calm, 4.1),
        "calm water stays still"
    );
    let stirred = Water {
        disturbance: 1.0,
        ..calm
    };
    let first = at(&mut renderer, stirred, 3.0);
    // To judge the rings by eye: raw 640 × 640 RGBA frames, still and
    // stirred over a second and a half.
    if let Some(folder) = std::env::var_os("AXCENITY_WATER_PICTURES") {
        let folder = std::path::Path::new(&folder);
        std::fs::write(folder.join("still.rgba"), &quiet).unwrap();
        for time in [3.0, 3.5, 4.0, 4.5] {
            let frame = at(&mut renderer, stirred, time);
            std::fs::write(folder.join(format!("stirred-{time:.1}.rgba")), frame).unwrap();
        }
    }
    let changed = |a: &[u8], b: &[u8]| {
        a.chunks(4)
            .zip(b.chunks(4))
            .filter(|(a, b)| a.iter().zip(*b).any(|(a, b)| a.abs_diff(*b) > 6))
            .count()
    };
    // A handful of small rings at a time, the far ones faded out: more
    // than half a percent of the frame stirred.
    let area = (STIR_SIZE * STIR_SIZE) as usize;
    assert!(
        changed(&quiet, &first) * 200 > area,
        "rings show: {}",
        changed(&quiet, &first)
    );
    assert!(
        changed(&first, &at(&mut renderer, stirred, 4.1)) * 200 > area,
        "and spread"
    );
    eprintln!("stirred {} of {area} pixels", changed(&quiet, &first));
    assert!(
        first == at(&mut renderer, stirred, 3.0),
        "the same at the same time"
    );
}
