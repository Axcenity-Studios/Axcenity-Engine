//! Grass layers (foliage plan G2, renderer/grass.rs): tufts grow only
//! where their ground says they do, not in holes or on bare ground, and
//! they're drawn in the depth and normal prepass too, and they brown with
//! the time of year. An ignored test
//! writes stills of a meadow for looking at
//! (`AXCENITY_GRASS_STILLS=<folder> cargo test -p axcenity-render
//! grass_stills -- --ignored`).

use std::sync::Arc;

use glam::{Mat4, Vec3};

use super::*;
use crate::graphics::{AmbientOcclusion, AntiAliasing, Quality};
use crate::{GraphicsSettings, GrassField, GrassGround, GrassLook};

/// Flat ground at Y 0 from -`half` to `half` units on X and Z, a sample a
/// unit, with `grows(x, z)` (world units) saying how much grows there and
/// holes where it's below 0.
fn flat_ground(key: u64, half: f32, grows: impl Fn(f32, f32) -> f32) -> Arc<GrassGround> {
    let samples = (2.0 * half) as u32 + 1;
    let mut values = Vec::with_capacity((samples * samples) as usize);
    for z in 0..samples {
        for x in 0..samples {
            let (wx, wz) = (x as f32 - half, z as f32 - half);
            let grows = grows(wx, wz);
            values.push([0.0, if grows < 0.0 { -1.0 } else { grows }]);
        }
    }
    Arc::new(GrassGround {
        key,
        samples_x: samples,
        samples_z: samples,
        origin: [-half, -half],
        cell: [1.0, 1.0],
        height_range: [0.0, 0.0],
        samples: values,
        mown: Vec::new(),
        edge: Vec::new(),
        edge_split: 1,
    })
}

/// A field of terrain ground 200 units across, soil-coloured.
fn soil() -> DrawItem {
    ground_of(77, [0.33, 0.27, 0.19])
}

/// A field of terrain ground 200 units across of `color`, its layers kept
/// by `key`.
fn ground_of(key: u64, color: [f32; 3]) -> DrawItem {
    let layers = Arc::new(crate::TerrainLayers {
        id: key,
        key,
        layers: vec![crate::TerrainLayer {
            color,
            roughness: 0.95,
            macro_variation: 0.6,
            shore_wetness: 0.0,
            submerged_color: [1.0; 3],
            ..terrain::tests::layer()
        }],
        view: crate::TerrainView::Shaded,
        height_range: [0.0, 1.0],
        grid_origin: [-100.0, -100.0],
        grid_cell: [200.0, 200.0],
        on_mesh: false,
        aging: Vec::new(),
        shore: None,
    });
    DrawItem {
        lod_bias: 1.0,
        shape: Shape::Mesh(Arc::new(Ground)),
        transform: Mat4::from_scale(Vec3::new(10.0, 1.0, 10.0)),
        material: Material {
            terrain: Some(crate::TerrainSurface {
                layers,
                weights: [
                    Arc::new(Weights(7701, [255, 0, 0, 0])),
                    Arc::new(Weights(7702, [0; 4])),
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
    }
}

/// Daylight from a clear sky, seen from `eye` toward `at`.
fn daylight(eye: Vec3, at: Vec3) -> DrawList {
    let mut list = list_of(vec![soil()]);
    list.sky = Sky {
        top_color: [0.35, 0.55, 0.9],
        horizon_color: [0.75, 0.82, 0.9],
        ground_color: [0.2, 0.18, 0.14],
        environment_intensity: 1.0,
        ..Sky::default()
    };
    list.sun = Sun {
        direction: Vec3::new(0.5, 0.75, 0.35).normalize(),
        color: [1.0, 0.96, 0.9],
        intensity: 2.5,
    };
    list.ambient = AmbientLight {
        color: [1.0; 3],
        intensity: 0.4,
        occlusion: 1.0,
        sky_occlusion: 0.0,
    };
    list.camera = Camera {
        position: eye,
        look_at: at,
        fov_y_degrees: 50.0,
    };
    list
}

fn draw(device: &wgpu::Device, queue: &wgpu::Queue, list: &DrawList, size: (u32, u32)) -> Vec<u8> {
    let mut renderer = TextureRenderer::new(device, queue, size.0, size.1);
    renderer.set_graphics(&GraphicsSettings {
        anti_aliasing: Some(AntiAliasing::Off),
        ambient_occlusion: Some(AmbientOcclusion::Off),
        ..msaa_preset(Quality::High)
    });
    // Twice, so the second frame has the first's prepass and history.
    renderer.render(list).unwrap();
    renderer.render(list).unwrap();
    renderer.read_pixels()
}

/// How many of the pixels in the box from `from` to `to` changed by more
/// than a few levels between `a` and `b`, as a share.
fn changed(a: &[u8], b: &[u8], width: u32, from: (u32, u32), to: (u32, u32)) -> f32 {
    let mut count = 0;
    let mut total = 0;
    for y in from.1..to.1 {
        for x in from.0..to.0 {
            let i = ((y * width + x) * 4) as usize;
            let differs = (0..3).any(|c| a[i + c].abs_diff(b[i + c]) > 6);
            count += usize::from(differs);
            total += 1;
        }
    }
    count as f32 / total as f32
}

#[test]
fn grass_grows_only_where_its_ground_says() {
    let Some((device, queue)) = test_device() else {
        eprintln!("skipped: no graphics adapter on this machine");
        return;
    };
    // Seen from straight above: grass on the left half (x < 0), bare ground
    // on the right, and a hole in the middle of the left half.
    let eye = Vec3::new(0.0, 30.0, 0.0);
    let mut bare = daylight(eye, Vec3::new(0.0, 0.0, -0.001));
    bare.camera.fov_y_degrees = 60.0;
    let ground = flat_ground(1, 30.0, |x, z| {
        if x >= 0.0 {
            0.0
        } else if (x + 10.0).abs() < 3.0 && z.abs() < 3.0 {
            -1.0
        } else {
            1.0
        }
    });
    let mut grassy = bare.clone();
    grassy.grass.push(GrassField {
        id: 1,
        terrain: 0,
        ground,
        look: GrassLook {
            clumping: 0.0,
            ..GrassLook::default()
        },
    });
    let size = (96, 96);
    let before = draw(&device, &queue, &bare, size);
    let after = draw(&device, &queue, &grassy, size);
    // The frame shows about 34 units across: the left quarter is grass, the
    // right quarter bare, and the hole round (-10, 0) is about 8 pixels across.
    let grass = changed(&before, &after, size.0, (4, 30), (24, 66));
    let bare_ground = changed(&before, &after, size.0, (72, 30), (92, 66));
    let hole = changed(&before, &after, size.0, (20, 46), (22, 50));
    eprintln!("changed: grass {grass}, bare {bare_ground}, hole {hole}");
    // Seen from 30 units up, past its first reach, the grass has thinned to
    // a quarter of its tufts: about a third of the ground shows blades.
    assert!(grass > 0.2, "grass on its ground: {grass}");
    assert!(bare_ground < 0.02, "none on bare ground: {bare_ground}");
    assert!(hole < 0.5 * grass, "less over the hole: {hole}");
}

#[test]
fn no_grass_grows_under_a_part_on_its_ground() {
    let Some((device, queue)) = test_device() else {
        eprintln!("skipped: no graphics adapter on this machine");
        return;
    };
    // Seen from straight above: grass grows all over, but the right half
    // (x > 0) is under a part (its edge, on a grid twice as fine as the
    // samples, below 0 there).
    let eye = Vec3::new(0.0, 30.0, 0.0);
    let mut bare = daylight(eye, Vec3::new(0.0, 0.0, -0.001));
    bare.camera.fov_y_degrees = 60.0;
    let mut ground = flat_ground(1, 30.0, |_, _| 1.0);
    {
        let ground = Arc::make_mut(&mut ground);
        let row = (ground.samples_x - 1) * 2 + 1;
        ground.edge_split = 2;
        ground.edge = (0..row * row)
            .map(|i| -(ground.origin[0] + (i % row) as f32 * 0.5))
            .collect();
    }
    let mut grassy = bare.clone();
    grassy.grass.push(GrassField {
        id: 1,
        terrain: 0,
        ground,
        look: GrassLook {
            clumping: 0.0,
            ..GrassLook::default()
        },
    });
    let size = (96, 96);
    let before = draw(&device, &queue, &bare, size);
    let after = draw(&device, &queue, &grassy, size);
    let grass = changed(&before, &after, size.0, (4, 30), (24, 66));
    let under = changed(&before, &after, size.0, (52, 30), (92, 66));
    eprintln!("changed: grass {grass}, under the part {under}");
    assert!(grass > 0.2, "grass beside it: {grass}");
    assert!(under < 0.02, "none under it: {under}");
}

#[test]
fn mown_grass_stands_lower_than_grass_left_to_grow() {
    let Some((device, queue)) = test_device() else {
        eprintln!("skipped: no graphics adapter on this machine");
        return;
    };
    // Low, 10 units from the field's edge, looking level across it: grass
    // grows on both halves, mown short on the right (x > 0), left to grow
    // on the left. Over the horizon only what stands taller than the eye
    // (0.6 units; blades 1.4 tall, mown to about a quarter) shows.
    let eye = Vec3::new(0.0, 0.6, 30.0);
    let bare = daylight(eye, Vec3::new(0.0, 0.6, 0.0));
    let mut ground = flat_ground(3, 20.0, |_, _| 1.0);
    {
        let ground = Arc::make_mut(&mut ground);
        let samples = ground.samples_x as usize;
        ground.mown = (0..ground.samples.len())
            .map(|i| {
                if (i % samples) as f32 - 20.0 > 0.0 {
                    200
                } else {
                    0
                }
            })
            .collect();
    }
    let mut grassy = bare.clone();
    grassy.grass.push(GrassField {
        id: 3,
        terrain: 0,
        ground,
        look: GrassLook {
            clumping: 0.0,
            ..GrassLook::default()
        },
    });
    let size = (96, 96);
    let before = draw(&device, &queue, &bare, size);
    let after = draw(&device, &queue, &grassy, size);
    // Rows just over the horizon (row 48), left and right of the middle.
    let grown = changed(&before, &after, size.0, (4, 38), (40, 47));
    let mown = changed(&before, &after, size.0, (56, 38), (92, 47));
    eprintln!("over the horizon: grown {grown}, mown {mown}");
    assert!(
        grown > 0.05,
        "grass left to grow stands over the eye: {grown}"
    );
    assert!(
        mown < 0.5 * grown,
        "mown grass stands lower: {mown} vs {grown}"
    );
}

#[test]
fn grass_is_in_the_depth_prepass() {
    let Some((device, queue)) = test_device() else {
        eprintln!("skipped: no graphics adapter on this machine");
        return;
    };
    // Low, looking along the ground: with ambient occlusion on, the grass
    // must be in the prepass or the frame would shade the soil behind it.
    let mut list = daylight(Vec3::new(0.0, 2.0, 12.0), Vec3::new(0.0, 0.5, 0.0));
    list.grass.push(GrassField {
        id: 2,
        terrain: 0,
        ground: flat_ground(2, 20.0, |_, _| 1.0),
        look: GrassLook::default(),
    });
    let mut renderer = TextureRenderer::new(&device, &queue, 64, 64);
    renderer.set_graphics(&GraphicsSettings {
        anti_aliasing: Some(AntiAliasing::Off),
        ambient_occlusion: Some(AmbientOcclusion::High),
        ..msaa_preset(Quality::High)
    });
    renderer.render(&list).unwrap();
    let stats = renderer.stats();
    // The soil, then the grass's eight buckets.
    assert!(
        stats.prepass_draws >= 9,
        "prepass draws: {}",
        stats.prepass_draws
    );
    // Timed on its own, where the GPU can stamp between draws.
    use crate::{DrawnPart, PartPass};
    if stats
        .part_time(PartPass::Scene, DrawnPart::Terrain)
        .is_some()
    {
        assert!(
            stats
                .part_time(PartPass::Prepass, DrawnPart::Grass)
                .is_some()
        );
        assert!(stats.part_time(PartPass::Scene, DrawnPart::Grass).is_some());
    }
}

#[test]
fn a_shown_view_makes_the_grass_pass_before_the_first_grass_without_waiting() {
    let Some((device, queue)) = test_device() else {
        eprintln!("skipped: no graphics adapter on this machine");
        return;
    };
    let bare = daylight(Vec3::new(0.0, 2.0, 12.0), Vec3::new(0.0, 0.5, 0.0));
    let mut grassy = bare.clone();
    grassy.grass.push(GrassField {
        id: 3,
        terrain: 0,
        ground: flat_ground(3, 20.0, |_, _| 1.0),
        look: GrassLook::default(),
    });
    let mut renderer = TextureRenderer::new(&device, &queue, 64, 64);
    renderer.set_graphics(&GraphicsSettings {
        anti_aliasing: Some(AntiAliasing::Off),
        ambient_occlusion: Some(AmbientOcclusion::Off),
        ..msaa_preset(Quality::High)
    });
    renderer.scene.lit_pipelines_as_shown = true;
    // A terrain without grass starts the grass's pass in the background.
    renderer.render(&bare).unwrap();
    assert!(renderer.scene.grass.is_none());
    assert!(
        renderer.scene.grass_warming.is_some(),
        "the grass pass is being made"
    );
    // Grass while it's still on its way waits (no fields are drawn), and
    // the frame doesn't make a pass of its own meanwhile.
    renderer.render(&grassy).unwrap();
    if renderer.scene.grass_warming.is_some() {
        assert!(renderer.scene.grass.is_none(), "the frame didn't wait");
    }
    let started = std::time::Instant::now();
    while renderer.scene.grass_warming.is_some() {
        assert!(
            started.elapsed().as_secs() < 900,
            "the grass pass never came"
        );
        std::thread::sleep(std::time::Duration::from_millis(100));
        renderer.render(&grassy).unwrap();
    }
    // It came with its pipelines: drawing grass builds none in the frame.
    let pass = renderer.scene.grass.as_ref().expect("the pass came");
    assert!(pass.has_pipelines());
    renderer.render(&grassy).unwrap();
    assert!(
        renderer.stats().prepass_draws >= 9,
        "the grass is drawn: {}",
        renderer.stats().prepass_draws
    );
    // And it's kept once the grass is gone, for the next stroke.
    renderer.render(&bare).unwrap();
    assert!(renderer.scene.grass.is_some());
    assert!(renderer.scene.grass_warming.is_none());
}

#[test]
fn lying_snow_buries_the_grass_and_mats_most_of_it_down() {
    let Some((device, queue)) = test_device() else {
        eprintln!("skipped: no graphics adapter on this machine");
        return;
    };
    // Low over a meadow, as a player sees it, with no weather field: the
    // grass must agree with the snow's lift anywhere, not only round the
    // camera (2026-12-06: Paul's grass stood green out of a winter's snow).
    let meadow = |grass: bool, cover: f32, thickness: f32| {
        let mut list = daylight(Vec3::new(0.0, 3.0, 12.0), Vec3::new(0.0, 0.4, 0.0));
        list.weather.snow = cover;
        list.weather.snow_thickness = thickness;
        if grass {
            list.grass.push(GrassField {
                id: 4,
                terrain: 0,
                ground: flat_ground(4, 30.0, |_, _| 1.0),
                look: GrassLook {
                    blade_height: 0.9,
                    ..GrassLook::default()
                },
            });
        }
        list
    };
    let size = (96, 64);
    let area = ((0, 24), (96, 64));
    let changed_by_grass = |cover: f32, thickness: f32| {
        let bare = draw(&device, &queue, &meadow(false, cover, thickness), size);
        let grassy = draw(&device, &queue, &meadow(true, cover, thickness), size);
        changed(&bare, &grassy, size.0, area.0, area.1)
    };
    let summer = changed_by_grass(0.0, 0.0);
    let dusting = changed_by_grass(1.0, 0.12);
    let deep = changed_by_grass(1.0, 1.2);
    eprintln!("grass shows: summer {summer}, dusting {dusting}, deep {deep}");
    assert!(summer > 0.5, "a summer meadow is grass: {summer}");
    // Under a dusting most tufts are matted down and the rest pressed over,
    // their tops showing: some grass, much less than in summer.
    assert!(dusting > 0.02, "tops show over a dusting: {dusting}");
    assert!(
        dusting < 0.5 * summer,
        "most is matted down: {dusting} of {summer}"
    );
    // Snow deeper than the grass is tall buries all of it.
    assert!(deep < 0.02, "none over deep snow: {deep}");
}

/// Vegetation touch (Paul 2026-12-23: "allows vegetative objects to move
/// when a character or object is present or moving through them"): grass
/// under something standing in it is pressed over, so seen low across the
/// meadow less of it stands up into view; something hovering over it, or
/// far off, leaves it standing; a trail it left presses it too.
#[test]
fn grass_under_what_stands_in_it_is_pressed_over() {
    let Some((device, queue)) = test_device() else {
        eprintln!("skipped: no graphics adapter on this machine");
        return;
    };
    let meadow = |grass: bool, touch: Option<crate::PlantTouch>| {
        let mut list = daylight(Vec3::new(0.0, 0.45, 10.0), Vec3::new(0.0, 0.45, 0.0));
        if grass {
            list.grass.push(GrassField {
                id: 5,
                terrain: 0,
                ground: flat_ground(5, 30.0, |_, _| 1.0),
                look: GrassLook {
                    blade_height: 0.9,
                    ..GrassLook::default()
                },
            });
        }
        list.plant_touches.extend(touch);
        list
    };
    // Something wide standing over all the meadow in view.
    let wide = |bottom: f32, trodden: bool| crate::PlantTouch {
        from: glam::Vec2::new(-5.0, -10.0),
        to: glam::Vec2::new(5.0, -10.0),
        bottom,
        top: bottom + 2.0,
        radius: 60.0,
        strength: 1.0,
        trodden,
    };
    let size = (96, 64);
    // Over the eye's level: only grass standing up reaches there.
    let area = ((0, 12), (96, 31));
    // One renderer for every frame (each new one holds its own grass
    // buffers), each list drawn twice so it has its own prepass.
    let mut renderer = TextureRenderer::new(&device, &queue, size.0, size.1);
    renderer.set_graphics(&GraphicsSettings {
        anti_aliasing: Some(AntiAliasing::Off),
        ambient_occlusion: Some(AmbientOcclusion::Off),
        ..msaa_preset(Quality::High)
    });
    let mut draw = |list: &DrawList| {
        renderer.render(list).unwrap();
        renderer.render(list).unwrap();
        renderer.read_pixels()
    };
    let bare = draw(&meadow(false, None));
    let mut standing = |touch: Option<crate::PlantTouch>| {
        let grassy = draw(&meadow(true, touch));
        changed(&bare, &grassy, size.0, area.0, area.1)
    };
    let free = standing(None);
    let pressed = standing(Some(wide(0.0, false)));
    let trodden = standing(Some(wide(0.0, true)));
    let hovering = standing(Some(wide(3.0, false)));
    eprintln!(
        "grass standing: free {free}, pressed {pressed}, trodden {trodden}, hovering {hovering}"
    );
    assert!(free > 0.2, "grass stands into view: {free}");
    assert!(pressed < 0.25 * free, "pressed over: {pressed} of {free}");
    assert!(trodden < 0.25 * free, "trodden over: {trodden} of {free}");
    assert!(
        (hovering - free).abs() < 0.02,
        "something over the grass leaves it: {hovering} vs {free}"
    );
}

/// Paul's new project (2026-12-29): each tuft of the Lowland Forest's
/// grass stood on a flat brown sheet. It was the tuft's thatch, a mat of
/// litter as wide as the tufts were apart, lying flat at its foot (and
/// before that, 2026-12-07, black spots on wet ground). Grass has none now:
/// on pale ground, dry or wet, only the blades darken it, so few pixels
/// are much darker than the bare ground.
#[test]
fn grass_lays_no_dark_mat_on_pale_ground() {
    let Some((device, queue)) = test_device() else {
        eprintln!("skipped: no graphics adapter on this machine");
        return;
    };
    let meadow = |grass: bool, wet: f32| {
        let mut list = daylight(Vec3::new(0.0, 2.5, 3.0), Vec3::new(0.0, 0.0, 0.0));
        list.sun.intensity = 0.2;
        list.weather.wetness = wet;
        list.items[0] = ground_of(78, [0.9; 3]);
        if grass {
            list.grass.push(GrassField {
                id: 4,
                terrain: 0,
                ground: flat_ground(4, 30.0, |_, _| 1.0),
                look: GrassLook {
                    blade_height: 0.5,
                    ..GrassLook::default()
                },
            });
        }
        list
    };
    // One renderer for every frame: a renderer each runs the software GPU
    // out of memory.
    let size = (160, 100);
    let mut renderer = TextureRenderer::new(&device, &queue, size.0, size.1);
    renderer.set_graphics(&GraphicsSettings {
        anti_aliasing: Some(AntiAliasing::Off),
        ambient_occlusion: Some(AmbientOcclusion::Off),
        ..msaa_preset(Quality::High)
    });
    let mut sums = |list: &DrawList| -> Vec<u32> {
        renderer.render(list).unwrap();
        renderer.render(list).unwrap();
        // The near half of the frame, where a mat would be several pixels.
        let pixels = renderer.read_pixels();
        pixels[(size.0 * size.1 / 2 * 4) as usize..]
            .chunks(4)
            .map(|p| p[..3].iter().map(|&c| u32::from(c)).sum())
            .collect()
    };
    // The share of pixels darker than half the bare ground's middle.
    let dark = |sums: &[u32], bare: &[u32]| {
        let mut sorted = bare.to_vec();
        sorted.sort_unstable();
        let middle = sorted[sorted.len() / 2];
        sums.iter().filter(|&&s| s * 2 < middle).count() as f32 / sums.len() as f32
    };
    let dry_bare = sums(&meadow(false, 0.0));
    let dry = sums(&meadow(true, 0.0));
    let wet_bare = sums(&meadow(false, 1.0));
    let wet = sums(&meadow(true, 1.0));
    let (dry_dark, wet_dark) = (dark(&dry, &dry_bare), dark(&wet, &wet_bare));
    eprintln!("dark: dry {dry_dark}, wet {wet_dark}");
    // With the thatch, dry, 0.54 of the near half was that dark; without
    // it 0.25, the blades' own shade.
    assert!(dry_dark < 0.4, "dry, no dark mat: {dry_dark}");
    assert!(wet_dark < 0.4, "wet, no black spots: {wet_dark}");
}

/// Paul's showcase review (2026-12-14): the grass didn't change colour
/// with the seasons. Its blades brown toward straw, in drifts, as the
/// year dries (late summer some, autumn most), and spring's come in
/// lighter. The ground under it is soil, which keeps its colour, so only
/// the blades change.
#[test]
fn the_grass_browns_through_autumn_and_freshens_in_spring() {
    let Some((device, queue)) = test_device() else {
        eprintln!("skipped: no graphics adapter on this machine");
        return;
    };
    let meadow = |season: crate::Season, dry_color: Option<[f32; 3]>| {
        let mut list = daylight(Vec3::new(0.0, 3.0, 12.0), Vec3::new(0.0, 0.4, 0.0));
        list.season = season;
        let look = GrassLook::default();
        list.grass.push(GrassField {
            id: 4,
            terrain: 0,
            ground: flat_ground(4, 30.0, |_, _| 1.0),
            look: GrassLook {
                blade_height: 0.9,
                dry_color: dry_color.unwrap_or(look.dry_color),
                ..look
            },
        });
        list
    };
    // One renderer for every frame: a renderer each runs the software GPU
    // out of memory.
    let size = (96, 64);
    let mut renderer = TextureRenderer::new(&device, &queue, size.0, size.1);
    renderer.set_graphics(&GraphicsSettings {
        anti_aliasing: Some(AntiAliasing::Off),
        ambient_occlusion: Some(AmbientOcclusion::Off),
        ..msaa_preset(Quality::High)
    });
    // The mean linear colour of the frame's lower part, all grass.
    let mut colour_of = |season: crate::Season, dry_color: Option<[f32; 3]>| -> Vec3 {
        let list = meadow(season, dry_color);
        renderer.render(&list).unwrap();
        renderer.render(&list).unwrap();
        let pixels = renderer.read_pixels();
        let linear = |byte: u8| (f32::from(byte) / 255.0).powf(2.2);
        let rows = 24..size.1;
        let mut sum = Vec3::ZERO;
        for y in rows.clone() {
            for x in 0..size.0 {
                let i = ((y * size.0 + x) * 4) as usize;
                sum += Vec3::new(
                    linear(pixels[i]),
                    linear(pixels[i + 1]),
                    linear(pixels[i + 2]),
                );
            }
        }
        sum / (rows.len() as u32 * size.0) as f32
    };
    let mut colour = |season: crate::Season| colour_of(season, None);
    let warmth = |c: Vec3| c.x / c.y.max(1e-4);
    let summer = colour(crate::Season::default());
    let late_summer = colour(crate::Season {
        turned: 0.12,
        dry: 0.3,
        ..crate::Season::default()
    });
    let autumn = colour(crate::Season {
        turned: 1.0,
        bare: 0.7,
        dry: 0.65,
        ..crate::Season::default()
    });
    let spring = colour(crate::Season {
        fresh: 1.0,
        ..crate::Season::default()
    });
    // A layer whose own straw is olive (Overgrown Street's) still dries to
    // straw: until 2026-12-15 its autumn grass read green.
    let olive = Some([0.36, 0.4, 0.2]);
    let olive_summer = colour_of(crate::Season::default(), olive);
    let olive_autumn = colour_of(
        crate::Season {
            turned: 1.0,
            bare: 0.7,
            dry: 0.65,
            ..crate::Season::default()
        },
        olive,
    );
    eprintln!(
        "grass: summer {summer}, late summer {late_summer}, autumn {autumn}, spring {spring}; \
         olive straw: summer {olive_summer}, autumn {olive_autumn}"
    );
    assert!(
        warmth(olive_autumn) > 1.4 * warmth(olive_summer),
        "with an olive DryColor autumn's grass {olive_autumn} is still straw against {olive_summer}"
    );
    assert!(
        warmth(late_summer) > 1.1 * warmth(summer),
        "late summer's grass {late_summer} is browner than summer's {summer}"
    );
    assert!(
        warmth(autumn) > 1.1 * warmth(late_summer) && warmth(autumn) > 1.3 * warmth(summer),
        "autumn's grass {autumn} is mostly straw against {late_summer} and {summer}"
    );
    assert!(
        spring.y > summer.y,
        "spring's grass {spring} is lighter than summer's {summer}"
    );
}

/// Writes a PPM picture.
fn write_ppm(path: &std::path::Path, pixels: &[u8], (width, height): (u32, u32)) {
    let mut bytes = format!("P6 {width} {height} 255\n").into_bytes();
    for pixel in pixels.chunks(4) {
        bytes.extend_from_slice(&pixel[..3]);
    }
    std::fs::write(path, bytes).unwrap();
}

#[test]
#[ignore = "writes stills for looking at: set AXCENITY_GRASS_STILLS"]
fn grass_stills() {
    let Some(folder) = std::env::var_os("AXCENITY_GRASS_STILLS") else {
        return;
    };
    let folder = std::path::PathBuf::from(folder);
    std::fs::create_dir_all(&folder).unwrap();
    let Some((device, queue)) = test_device() else {
        eprintln!("skipped: no graphics adapter on this machine");
        return;
    };
    let size = (640, 360);
    let ground = flat_ground(3, 90.0, |x, z| {
        // A worn path across the meadow.
        ((z - 0.25 * x).abs() - 1.5).clamp(0.0, 1.5) / 1.5
    });
    let meadow = |look: GrassLook| {
        let mut list = daylight(Vec3::new(0.0, 3.2, 14.0), Vec3::new(0.0, 0.4, 0.0));
        list.wind = Vec3::new(6.0, 0.0, 2.0);
        list.time = 3.0;
        list.post.enabled = true;
        list.grass.push(GrassField {
            id: 3,
            terrain: 0,
            ground: ground.clone(),
            look,
        });
        list
    };
    let mut views: Vec<(&str, DrawList)> = vec![
        ("meadow", meadow(GrassLook::default())),
        (
            "dry",
            meadow(GrassLook {
                dryness: 0.7,
                dead_brush: 0.12,
                ..GrassLook::default()
            }),
        ),
        (
            "weedy",
            meadow(GrassLook {
                weeds: 0.35,
                flowers: 0.12,
                seed_heads: 0.12,
                ..GrassLook::default()
            }),
        ),
        (
            "lawn",
            meadow(GrassLook {
                blade_height: 0.35,
                density: 30.0,
                clumping: 0.1,
                lean: 0.2,
                weeds: 0.05,
                flowers: 0.0,
                seed_heads: 0.0,
                dead_brush: 0.0,
                ..GrassLook::default()
            }),
        ),
    ];
    let mut snowy = meadow(GrassLook::default());
    snowy.weather.snow = 0.5;
    snowy.weather.snow_thickness = 0.3;
    views.push(("snow", snowy));
    let mut winter = meadow(GrassLook::default());
    winter.weather.snow = 1.0;
    winter.weather.snow_thickness = 0.15;
    views.push(("snow-dusting", winter));
    let mut deep = meadow(GrassLook::default());
    deep.weather.snow = 1.0;
    deep.weather.snow_thickness = 1.5;
    views.push(("snow-deep", deep));
    let mut rain = meadow(GrassLook::default());
    rain.weather.wetness = 0.9;
    rain.weather.rain = 0.8;
    rain.sun.intensity = 0.4;
    views.push(("rain", rain));
    let mut close = meadow(GrassLook {
        weeds: 0.25,
        flowers: 0.08,
        seed_heads: 0.1,
        dead_brush: 0.08,
        ..GrassLook::default()
    });
    close.camera.position = Vec3::new(0.0, 1.6, 5.0);
    close.camera.look_at = Vec3::new(0.0, 0.3, 0.0);
    views.push(("close", close));
    for (name, list) in views {
        let mut renderer = TextureRenderer::new(&device, &queue, size.0, size.1);
        renderer.set_graphics(&msaa_preset(Quality::High));
        renderer.render(&list).unwrap();
        renderer.render(&list).unwrap();
        let pixels = renderer.read_pixels();
        write_ppm(&folder.join(format!("{name}.ppm")), &pixels, size);
        eprintln!("{name}: {} draws", renderer.stats().batches);
    }
}

/// The mean colour (0 to 255 a channel) of the pixels of `pixels` (`size`,
/// seen from `list`'s camera) whose ground (Y 0) lies between `near` and
/// `far` units from the camera.
fn ground_colour(
    list: &DrawList,
    pixels: &[u8],
    size: (u32, u32),
    (near, far): (f32, f32),
) -> Vec3 {
    let camera = &list.camera;
    let forward = (camera.look_at - camera.position).normalize();
    let right = forward.cross(Vec3::Y).normalize();
    let up = right.cross(forward);
    let half = (camera.fov_y_degrees.to_radians() * 0.5).tan();
    let aspect = size.0 as f32 / size.1 as f32;
    let (mut sum, mut count) = (Vec3::ZERO, 0u32);
    for y in 0..size.1 {
        for x in 0..size.0 {
            let ndc_x = 2.0 * (x as f32 + 0.5) / size.0 as f32 - 1.0;
            let ndc_y = 1.0 - 2.0 * (y as f32 + 0.5) / size.1 as f32;
            let toward = forward + right * (ndc_x * half * aspect) + up * (ndc_y * half);
            if toward.y >= -1e-4 {
                continue;
            }
            let t = -camera.position.y / toward.y;
            let distance = (toward * t).length();
            if distance < near || distance > far {
                continue;
            }
            let i = ((y * size.0 + x) * 4) as usize;
            let [r, g, b] = [pixels[i], pixels[i + 1], pixels[i + 2]].map(f32::from);
            sum += Vec3::new(r, g, b);
            count += 1;
        }
    }
    assert!(count > 50, "pixels between {near} and {far}: {count}");
    sum / count as f32
}

/// Seen from up high, the ground past where grass ends takes on the
/// grass's colour (`under_grass` in terrain.wgsl), so its blades don't
/// stop at their reach on bare soil. Before 2026-12-24 they left a patch
/// round the camera with an edge that moved with it (Overgrown Street,
/// Paul: "there shouldn't be an edge"). Only the colour is checked here:
/// how bright the far grass should be next to the blades depends on the
/// light and the blades (`FAR_SHADE` was matched to Overgrown Street's on
/// the PC), and in this test's meadow it comes out greener and lighter
/// than the blades seen from here.
#[test]
fn the_ground_past_where_grass_ends_takes_on_its_colour() {
    let Some((device, queue)) = test_device() else {
        eprintln!("skipped: no graphics adapter on this machine");
        return;
    };
    let reach = 60.0;
    let meadow = |terrain: u64| {
        let mut list = daylight(Vec3::new(0.0, 15.0, 0.0), Vec3::new(0.0, 0.0, -30.0));
        list.camera.fov_y_degrees = 60.0;
        list.grass.push(GrassField {
            id: 6,
            terrain,
            ground: flat_ground(6, 100.0, |_, _| 1.0),
            look: GrassLook {
                max_distance: reach,
                clumping: 0.0,
                ..GrassLook::default()
            },
        });
        list
    };
    let size = (128, 96);
    let green = |c: Vec3| c.y / c.element_sum().max(1.0);
    // The soil's own key is 77 (`soil`); 0 grows the grass on no terrain.
    let past = |terrain: u64| {
        let list = meadow(terrain);
        let pixels = draw(&device, &queue, &list, size);
        let inside = ground_colour(&list, &pixels, size, (0.3 * reach, 0.55 * reach));
        let past = ground_colour(&list, &pixels, size, (1.1 * reach, 1.5 * reach));
        eprintln!("terrain {terrain}: in the grass {inside:.1}, past it {past:.1}");
        past
    };
    let bare = past(0);
    let covered = past(77);
    // Measured 2026-12-24 on lavapipe: soil 104, 92, 80 (a green share of
    // 0.33); taking on the grass, 92, 108, 76 (0.39).
    assert!(
        green(covered) > green(bare) + 0.03,
        "the ground past the grass: {covered} (bare {bare})"
    );
    assert!(
        covered.element_sum() < 1.15 * bare.element_sum(),
        "no brighter than the soil: {covered} (bare {bare})"
    );
}

/// Near the camera, the ground between a sparse grass's clumps is its
/// floor of low blades and straw (`field_litter` in terrain.wgsl), greener
/// than the bare soil it was until 2026-12-29 (a Lowland Forest's grass
/// stood on soil, Paul's picture), and no darker mat.
#[test]
fn the_ground_between_tufts_near_by_is_their_litter_not_bare_soil() {
    let Some((device, queue)) = test_device() else {
        eprintln!("skipped: no graphics adapter on this machine");
        return;
    };
    let near = |terrain: u64| {
        let mut list = daylight(Vec3::new(0.0, 4.0, 0.0), Vec3::new(0.0, 0.0, -12.0));
        list.grass.push(GrassField {
            id: 6,
            terrain,
            ground: flat_ground(6, 40.0, |_, _| 1.0),
            look: GrassLook {
                density: 2.0,
                clumping: 0.65,
                clump_size: 5.0,
                ..GrassLook::default()
            },
        });
        list
    };
    let size = (128, 96);
    let green = |c: Vec3| c.y / c.element_sum().max(1.0);
    let ground = |terrain: u64| {
        let list = near(terrain);
        let pixels = draw(&device, &queue, &list, size);
        let colour = ground_colour(&list, &pixels, size, (5.0, 16.0));
        eprintln!("terrain {terrain}: {colour:.1}");
        colour
    };
    let bare = ground(0);
    let carpeted = ground(77);
    assert!(
        green(carpeted) > green(bare) + 0.015,
        "between the tufts: {carpeted} (bare {bare})"
    );
    assert!(
        carpeted.element_sum() > 0.85 * bare.element_sum(),
        "no dark mat: {carpeted} (bare {bare})"
    );
}
