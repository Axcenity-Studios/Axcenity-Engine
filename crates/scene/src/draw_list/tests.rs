use super::*;
use axcenity_core::{ClassName, Color3, InstanceId, Material as PartMaterial, Vector3};

fn camera() -> Camera {
    Camera {
        position: Vec3::Z,
        look_at: Vec3::ZERO,
        fov_y_degrees: 50.0,
    }
}

fn part(world: &mut World, properties: Vec<(&str, Value)>) -> InstanceId {
    let part = world.create(ClassName::Part).unwrap();
    world.set_parent(part, Some(world.workspace())).unwrap();
    for (name, value) in properties {
        world.set_property(part, name, value).unwrap();
    }
    part
}

#[test]
fn a_normal_map_cooked_as_bc5_is_handed_over_as_bc5_only_as_a_normal_map() {
    let folder = std::env::temp_dir().join(format!(
        "axcenity-scene-bc5-{}",
        axcenity_platform::process_id()
    ));
    let _ = std::fs::remove_dir_all(&folder);
    std::fs::create_dir_all(folder.join("assets")).unwrap();
    let path = "assets/Stone_Normal.png";
    image::RgbaImage::from_pixel(4, 4, image::Rgba([128, 128, 255, 255]))
        .save(folder.join(path))
        .unwrap();
    let bytes = std::fs::read(folder.join(path)).unwrap();
    let cooked = axcenity_assets::CookedTexture {
        format: axcenity_assets::CookedFormat::Bc5,
        width: 4,
        height: 4,
        levels: vec![vec![128; 16]; 3],
        has_alpha: false,
        average: [128, 128, 255, 255],
    };
    let stamp = axcenity_assets::SourceStamp::of(&folder.join(path), &bytes);
    axcenity_assets::write_cooked(&folder, path, stamp, &cooked).unwrap();
    let image = Assets::new(&folder).texture_blocking(path).unwrap();
    assert!(image.cooked().is_some());

    let normal = normal_texture(&image);
    assert_eq!(normal.bc5_levels().len(), 3);
    assert!(normal.bc7_levels().is_empty());
    // Anywhere else, the same image is decoded: BC5 has no blue.
    let color = texture(&image);
    assert!(color.bc5_levels().is_empty() && color.bc7_levels().is_empty());
    assert_ne!(normal.key(), color.key(), "kept apart on the GPU");
    assert_eq!(color.rgba(), [128, 128, 255, 255].repeat(16));
    let _ = std::fs::remove_dir_all(folder);
}

#[test]
fn ambient_occlusion_intensity_sets_the_ambient_lights_occlusion_within_0_to_2() {
    let mut world = World::new();
    let occlusion = |world: &World| {
        build_draw_list(world, &Assets::default(), camera())
            .ambient
            .occlusion
    };
    assert_eq!(occlusion(&world), 1.0);
    let lighting = world.lighting();
    for (set, drawn) in [(0.5, 0.5), (2.0, 2.0), (5.0, 2.0), (-1.0, 0.0)] {
        world
            .set_property(lighting, "AmbientOcclusionIntensity", Value::Number(set))
            .unwrap();
        assert_eq!(occlusion(&world), drawn);
    }
}

#[test]
fn lightings_automatic_exposure_is_handed_over_with_its_limits_kept_in_order() {
    let mut world = World::new();
    let auto = |world: &World| {
        build_draw_list(world, &Assets::default(), camera())
            .post
            .auto_exposure
    };
    // Off unless asked for: a world saved before it keeps its exposure.
    assert_eq!(auto(&world), None);
    let lighting = world.lighting();
    world
        .set_property(lighting, "AutoExposure", Value::Bool(true))
        .unwrap();
    assert_eq!(auto(&world), Some(axcenity_render::AutoExposure::default()));
    for (name, value) in [
        ("ExposureCompensation", 1.5),
        ("MinExposure", 3.0),
        ("MaxExposure", -1.0),
        ("ExposureAdaptationSpeed", -4.0),
        ("ExposureBrightenSpeed", -2.0),
        ("ExposureDarkKeep", 1.5),
        ("LocalExposure", 2.0),
    ] {
        world
            .set_property(lighting, name, Value::Number(value))
            .unwrap();
    }
    // A limit on the wrong side of 0 is 0, a speed below 0 is 0.
    assert_eq!(
        auto(&world),
        Some(axcenity_render::AutoExposure {
            compensation: 1.5,
            min_stops: 0.0,
            max_stops: 0.0,
            speed: 0.0,
            brighten_speed: 0.0,
            dark_keep: 1.0,
            local: 1.0,
            white_balance: 0.0,
        })
    );
}

#[test]
fn lightings_sky_image_is_handed_to_the_renderer_read_once() {
    let folder = std::env::temp_dir().join(format!(
        "axcenity-scene-sky-{}",
        axcenity_platform::process_id()
    ));
    let _ = std::fs::remove_dir_all(&folder);
    std::fs::create_dir_all(folder.join("assets/sky")).unwrap();
    let pixels = vec![image::Rgb([3.0f32, 2.0, 1.0]); 8 * 4];
    let mut bytes = Vec::new();
    image::codecs::hdr::HdrEncoder::new(&mut bytes)
        .encode(&pixels, 8, 4)
        .unwrap();
    std::fs::write(folder.join("assets/sky/noon.hdr"), bytes).unwrap();
    let assets = Assets::new(&folder);
    let mut world = World::new();
    let sky = |world: &World| build_draw_list(world, &assets, camera()).sky;
    assert_eq!(sky(&world).image, None, "no image by default");

    let lighting = world.lighting();
    world
        .set_property(
            lighting,
            "SkyImage",
            Value::String("assets/sky/noon.hdr".into()),
        )
        .unwrap();
    let image = sky(&world).image.expect("the sky image is drawn");
    assert_eq!(
        (image.width, image.height, image.rgb.len()),
        (8, 4, 8 * 4 * 3)
    );
    assert_eq!(sky(&world).image.unwrap().key, image.key, "read once");

    world
        .set_property(
            lighting,
            "SkyImage",
            Value::String("assets/sky/gone.hdr".into()),
        )
        .unwrap();
    assert_eq!(
        sky(&world).image,
        None,
        "a missing image falls back to the colors"
    );
    assert_eq!(assets.take_errors().len(), 1);
    let _ = std::fs::remove_dir_all(&folder);
}

fn only_item(world: &World) -> DrawItem {
    only_item_with(world, &Assets::default())
}

fn only_item_with(world: &World, assets: &Assets) -> DrawItem {
    let list = build_draw_list(world, assets, camera());
    assert_eq!(list.items.len(), 1);
    list.items[0].clone()
}

fn vector(x: f32, y: f32, z: f32) -> Value {
    Value::Vector3(Vector3::new(x, y, z))
}

#[test]
fn parts_become_draw_items_with_their_properties() {
    let mut world = World::new();
    part(
        &mut world,
        vec![
            ("Position", vector(1.0, 2.0, 3.0)),
            ("Size", vector(4.0, 5.0, 6.0)),
            ("Color", Value::Color3(Color3::new(1.0, 0.5, 0.0))),
            ("Metalness", Value::Number(1.0)),
            ("Roughness", Value::Number(0.25)),
        ],
    );

    let item = only_item(&world);
    assert_eq!(item.shape, Shape::Block);
    assert_eq!(
        item.transform.transform_point3(Vec3::splat(0.5)),
        Vec3::new(3.0, 4.5, 6.0)
    );
    assert_eq!(item.material.base_color, [1.0, 0.5, 0.0]);
    assert_eq!(item.material.metalness, 1.0);
    assert_eq!(item.material.roughness, 0.25);
    assert_eq!(item.material.opacity, 1.0);
}

#[test]
fn orientation_turns_around_y_after_x_after_z() {
    let mut world = World::new();
    part(
        &mut world,
        vec![
            ("Size", vector(4.0, 1.0, 2.0)),
            ("Orientation", vector(90.0, 90.0, 0.0)),
        ],
    );
    let item = only_item(&world);
    // The part's long (+X) side: X then Y turns it from +X to -Z.
    let end = item.transform.transform_point3(Vec3::new(0.5, 0.0, 0.0));
    assert!(end.abs_diff_eq(Vec3::new(0.0, 0.0, -2.0), 1e-5), "{end}");
    // Its top (+Y): 90° around X points it at +Z, then 90° around Y at +X.
    let top = item.transform.transform_point3(Vec3::new(0.0, 0.5, 0.0));
    assert!(top.abs_diff_eq(Vec3::new(0.5, 0.0, 0.0), 1e-5), "{top}");
}

#[test]
fn balls_and_cylinders_keep_round() {
    assert_eq!(
        mesh_scale(PartType::Ball, Vec3::new(4.0, 1.0, 2.0)),
        Vec3::ONE
    );
    assert_eq!(
        mesh_scale(PartType::Cylinder, Vec3::new(4.0, 3.0, 2.0)),
        Vec3::new(4.0, 2.0, 2.0)
    );
    assert_eq!(
        mesh_scale(PartType::Wedge, Vec3::new(4.0, 3.0, 2.0)),
        Vec3::new(4.0, 3.0, 2.0)
    );
}

#[test]
fn glass_is_see_through_and_neon_glows_in_its_color() {
    let color = Color3::new(0.2, 0.9, 1.0);
    for (material, opacity, glows) in [
        (PartMaterial::Glass, 0.3, false),
        (PartMaterial::Neon, 1.0, true),
    ] {
        let mut world = World::new();
        part(
            &mut world,
            vec![
                ("Material", Value::Material(material)),
                ("Color", Value::Color3(color)),
            ],
        );
        let item = only_item(&world);
        assert_eq!(item.material.opacity, opacity, "{material:?}");
        let expected_glow = if glows { [0.2, 0.9, 1.0] } else { [0.0; 3] };
        let boosted = expected_glow.map(|channel| channel * GLOW_BOOST);
        assert_eq!(item.material.emissive, boosted, "{material:?}");
    }
}

#[test]
fn every_shape_has_a_mesh() {
    let mut world = World::new();
    for shape in PartType::ALL {
        part(&mut world, vec![("Shape", Value::PartType(shape))]);
    }
    let shapes: Vec<Shape> = build_draw_list(&world, &Assets::default(), camera())
        .items
        .iter()
        .map(|item| item.shape.clone())
        .collect();
    // A capsule is a cylinder and a ball at each end.
    assert_eq!(
        shapes,
        [
            Shape::Block,
            Shape::Sphere,
            Shape::Cylinder,
            Shape::Wedge,
            Shape::Cylinder,
            Shape::Sphere,
            Shape::Sphere,
            Shape::CornerWedge
        ]
    );
}

#[test]
fn parts_outside_workspace_are_not_drawn() {
    let mut world = World::new();
    world.create(ClassName::Part).unwrap();
    assert!(
        build_draw_list(&world, &Assets::default(), camera())
            .items
            .is_empty()
    );
}

fn example_assets() -> Assets {
    Assets::new(std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../samples/projects/mesh"))
}

fn mesh_part(world: &mut World, mesh_id: &str) -> InstanceId {
    let part = world.create(ClassName::MeshPart).unwrap();
    world.set_parent(part, Some(world.workspace())).unwrap();
    world
        .set_property(part, "MeshId", Value::String(mesh_id.to_owned()))
        .unwrap();
    world
        .set_property(part, "Size", vector(8.0, 6.0, 8.0))
        .unwrap();
    part
}

#[test]
fn a_parts_weather_surface_goes_to_its_draw_items() {
    let surface = |item: &str| {
        Value::EnumItem(axcenity_core::EnumItem {
            enum_name: "WeatherSurface".to_owned(),
            item: item.to_owned(),
        })
    };
    let mut world = World::new();
    let block = part(&mut world, vec![]);
    assert_eq!(only_item(&world).weather, WeatherSurface::Auto);
    world
        .set_property(block, "WeatherSurface", surface("Interior"))
        .unwrap();
    assert_eq!(only_item(&world).weather, WeatherSurface::Interior);
    world
        .set_property(block, "WeatherSurface", surface("SnowBank"))
        .unwrap();
    assert_eq!(only_item(&world).weather, WeatherSurface::SnowBank);

    let mut world = World::new();
    let mesh = mesh_part(&mut world, "assets/models/pyramid.gltf");
    world
        .set_property(mesh, "WeatherSurface", surface("Exterior"))
        .unwrap();
    let assets = example_assets();
    assert_eq!(
        only_item_with(&world, &assets).weather,
        WeatherSurface::Exterior
    );
}

#[test]
fn a_mesh_part_draws_its_model_with_the_files_material() {
    let mut world = World::new();
    mesh_part(&mut world, "assets/models/pyramid.gltf");
    let assets = example_assets();
    let item = only_item_with(&world, &assets);
    let Shape::Mesh(mesh) = &item.shape else {
        panic!("drawn as {:?}", item.shape);
    };
    assert_eq!(mesh.positions().len(), mesh.uvs().len());
    // Size stretches the model's 1×1×1 box, like a block's.
    assert_eq!(
        item.transform.transform_point3(Vec3::splat(0.5)),
        Vec3::new(4.0, 3.0, 4.0)
    );
    assert!(item.material.base_color_texture.is_some());
    assert_eq!(item.material.roughness, 0.8);
    assert_eq!(item.material.opacity, 1.0);
    assert!(assets.take_errors().is_empty());
}

#[test]
fn a_surface_appearance_replaces_its_materials_maps() {
    // A project with the pyramid imported, so its texture is a file in it.
    let project = std::env::temp_dir().join("axcenity-scene-surface");
    let _ = std::fs::remove_dir_all(&project);
    std::fs::create_dir_all(&project).unwrap();
    let pyramid = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../samples/projects/mesh/assets/models/pyramid.gltf");
    let (mesh_id, model) = axcenity_assets::import_model(&project, &pyramid).unwrap();
    let base = model.primitives[0]
        .material
        .base_color_texture
        .clone()
        .unwrap();
    let texture = format!("assets/models/pyramid/{}", base.file.as_ref().unwrap());
    let assets = Assets::new(&project);

    let mut world = World::new();
    let part = mesh_part(&mut world, &mesh_id);
    let appearance = world.create(ClassName::SurfaceAppearance).unwrap();
    world.set_parent(appearance, Some(part)).unwrap();
    let set = |world: &mut World, name, value| {
        world.set_property(appearance, name, value).unwrap();
    };
    // For another material: the file's own maps are drawn.
    set(&mut world, "MaterialName", Value::String("Other".into()));
    assert!(
        only_item_with(&world, &assets)
            .material
            .base_color_texture
            .is_some()
    );

    set(
        &mut world,
        "MaterialName",
        Value::String("Sandstone".into()),
    );
    set(&mut world, "RoughnessMap", Value::String(texture));
    set(
        &mut world,
        "RoughnessChannel",
        Value::TextureChannel(TextureChannel::Green),
    );
    set(&mut world, "InvertRoughness", Value::Bool(true));
    let material = only_item_with(&world, &assets).material;
    // Its ColorMap is empty: no color texture.
    assert!(material.base_color_texture.is_none());
    let roughness = material.maps.roughness.unwrap();
    assert_eq!(
        (roughness.channel, roughness.invert),
        (Channel::Green, true)
    );
    assert_eq!(material.roughness, 1.0);
    assert!(assets.take_errors().is_empty());
    let _ = std::fs::remove_dir_all(&project);
}

#[test]
fn a_mesh_part_without_a_model_is_a_grey_box_and_the_reason_is_reported() {
    let assets = example_assets();
    for mesh_id in ["", "assets/models/missing.glb"] {
        let mut world = World::new();
        mesh_part(&mut world, mesh_id);
        let item = only_item_with(&world, &assets);
        assert_eq!(item.shape, Shape::Block, "{mesh_id:?}");
    }
    let errors = assets.take_errors();
    assert_eq!(errors.len(), 1, "{errors:?}");
    assert!(errors[0].contains("missing.glb"), "{errors:?}");
}

#[test]
fn a_part_draws_its_surface_appearance_color_map() {
    let project = std::env::temp_dir().join(format!(
        "axcenity-scene-part-texture-{}",
        axcenity_platform::process_id()
    ));
    let _ = std::fs::remove_dir_all(&project);
    std::fs::create_dir_all(project.join("assets/textures")).unwrap();
    let image = image::RgbaImage::from_pixel(1, 1, image::Rgba([200, 40, 40, 255]));
    let mut png = std::io::Cursor::new(Vec::new());
    image::DynamicImage::ImageRgba8(image)
        .write_to(&mut png, image::ImageFormat::Png)
        .unwrap();
    std::fs::write(project.join("assets/textures/swatch.png"), png.into_inner()).unwrap();
    let assets = Assets::new(&project);

    let mut world = World::new();
    let part = part(&mut world, vec![]);
    let appearance = world.create(ClassName::SurfaceAppearance).unwrap();
    world.set_parent(appearance, Some(part)).unwrap();
    world
        .set_property(
            appearance,
            "ColorMap",
            Value::String("assets/textures/swatch.png".into()),
        )
        .unwrap();

    let item = only_item_with(&world, &assets);
    assert!(item.material.base_color_texture.is_some());
    assert_eq!(item.uv_tile, 8.0);
    assert!(assets.take_errors().is_empty());
    let _ = std::fs::remove_dir_all(&project);
}

#[test]
fn a_part_takes_its_surface_appearances_clear_coat() {
    let assets = Assets::new(std::env::temp_dir());
    let mut world = World::new();
    let part = part(&mut world, vec![]);
    let appearance = world.create(ClassName::SurfaceAppearance).unwrap();
    world.set_parent(appearance, Some(part)).unwrap();
    // None by default.
    let item = only_item_with(&world, &assets);
    assert_eq!(item.material.clear_coat, 0.0);
    world
        .set_property(appearance, "ClearCoat", Value::Number(1.5))
        .unwrap();
    world
        .set_property(appearance, "ClearCoatRoughness", Value::Number(0.2))
        .unwrap();
    let item = only_item_with(&world, &assets);
    assert_eq!(
        (item.material.clear_coat, item.material.clear_coat_roughness),
        (1.0, 0.2),
        "held to 0 to 1"
    );
}

#[test]
fn a_part_takes_its_surface_appearances_detail_map() {
    let project = std::env::temp_dir().join(format!(
        "axcenity-scene-detail-map-{}",
        axcenity_platform::process_id()
    ));
    let _ = std::fs::remove_dir_all(&project);
    std::fs::create_dir_all(project.join("assets/textures")).unwrap();
    let image = image::RgbaImage::from_pixel(2, 2, image::Rgba([128, 128, 128, 128]));
    let mut png = std::io::Cursor::new(Vec::new());
    image::DynamicImage::ImageRgba8(image)
        .write_to(&mut png, image::ImageFormat::Png)
        .unwrap();
    std::fs::write(project.join("assets/textures/grain.png"), png.into_inner()).unwrap();
    let assets = Assets::new(&project);

    let mut world = World::new();
    let part = part(&mut world, vec![]);
    let appearance = world.create(ClassName::SurfaceAppearance).unwrap();
    world.set_parent(appearance, Some(part)).unwrap();
    assert!(
        only_item_with(&world, &assets)
            .material
            .maps
            .detail
            .is_none()
    );
    for (name, value) in [
        (
            "DetailMap",
            Value::String("assets/textures/grain.png".into()),
        ),
        ("DetailTiling", Value::Number(16.0)),
        ("DetailStrength", Value::Number(3.0)),
    ] {
        world.set_property(appearance, name, value).unwrap();
    }
    let item = only_item_with(&world, &assets);
    let detail = item.material.maps.detail.as_ref().expect("a detail map");
    assert_eq!(
        (detail.tiling, detail.strength),
        (16.0, 2.0),
        "strength held to 2"
    );
    assert!(assets.take_errors().is_empty());
    let _ = std::fs::remove_dir_all(&project);
}

#[test]
fn linear_to_srgb_undoes_the_renderers_conversion() {
    let percent = srgb([0.0, 1.0, 0.214]).map(|c| (c * 100.0).round());
    assert_eq!(percent, [0.0, 100.0, 50.0]);
}

#[test]
fn a_reflection_probe_reflects_in_its_parts_box_and_a_missing_bake_falls_back_to_the_sky() {
    let folder = std::env::temp_dir().join(format!(
        "axcenity-scene-probe-{}",
        axcenity_platform::process_id()
    ));
    let _ = std::fs::remove_dir_all(&folder);
    let path = axcenity_assets::probe_path("Hall");
    axcenity_assets::write_probe(&folder, &path, 2, &[0.5; 2 * 2 * 6 * 3]).unwrap();
    let assets = Assets::new(&folder);
    let mut world = World::new();
    let room = part(
        &mut world,
        vec![
            ("Size", vector(12.0, 6.0, 8.0)),
            ("Position", vector(1.0, 3.0, -2.0)),
            ("Orientation", vector(0.0, 90.0, 0.0)),
        ],
    );
    let probe = world.create(ClassName::ReflectionProbe).unwrap();
    world.set_parent(probe, Some(room)).unwrap();
    let probes = |world: &World| build_draw_list(world, &assets, camera()).reflection_probes;
    assert!(probes(&world).is_empty(), "not baked yet: the sky");

    world
        .set_property(probe, "Bake", Value::String(path.clone()))
        .unwrap();
    let drawn = probes(&world);
    assert_eq!(drawn.len(), 1);
    assert_eq!(drawn[0].center, Vec3::new(1.0, 3.0, -2.0));
    assert!(
        drawn[0]
            .half_size
            .abs_diff_eq(Vec3::new(6.0, 3.0, 4.0), 1e-5)
    );
    assert!((drawn[0].rotation * Vec3::X).abs_diff_eq(Vec3::NEG_Z, 1e-5));
    assert_eq!(drawn[0].blend_distance, 2.0);
    assert_eq!(drawn[0].image.size, 2);
    assert_eq!(probes(&world)[0].image.key, drawn[0].image.key, "read once");
    assert!(assets.take_errors().is_empty());

    world
        .set_property(
            probe,
            "Bake",
            Value::String("assets/probes/gone.probe.hdr".into()),
        )
        .unwrap();
    assert!(probes(&world).is_empty(), "a missing bake reflects the sky");
    assert!(probes(&world).is_empty());
    let errors = assets.take_errors();
    assert_eq!(errors.len(), 1, "reported once: {errors:?}");
    assert!(errors[0].contains("gone.probe.hdr"), "{errors:?}");
    let _ = std::fs::remove_dir_all(&folder);
}

#[test]
fn a_light_with_no_part_shines_from_its_own_position_and_turn() {
    let mut world = World::new();
    let light = world.create(ClassName::SpotLight).unwrap();
    world.set_parent(light, Some(world.workspace())).unwrap();
    world
        .set_property(light, "Position", vector(5.0, 8.0, -3.0))
        .unwrap();
    // Turned a quarter about X: its Direction (down) points along -Z.
    world
        .set_property(light, "Orientation", vector(90.0, 0.0, 0.0))
        .unwrap();
    let list = build_draw_list(&world, &Assets::default(), camera());
    assert_eq!(list.lights[0].position, Vec3::new(5.0, 8.0, -3.0));
    let direction = list.lights[0].cone.unwrap().direction;
    assert!(direction.abs_diff_eq(Vec3::NEG_Z, 1e-5), "{direction}");
    let markers = light_markers(&world);
    assert_eq!(markers[0].part, None, "it stands free, so it has an icon");
    assert_eq!(markers[0].kind, MarkerKind::Spot);

    // Put in a part, it shines from the part instead.
    let lamp = part(&mut world, vec![("Position", vector(0.0, 1.0, 0.0))]);
    world.set_parent(light, Some(lamp)).unwrap();
    let list = build_draw_list(&world, &Assets::default(), camera());
    assert!((list.lights[0].position - Vec3::new(0.0, 1.55, 0.0)).length() < 1e-4);
    assert_eq!(light_markers(&world)[0].part, Some(lamp));
}

#[test]
fn a_light_that_keeps_its_place_on_a_part_shines_from_its_offset_and_follows_the_part() {
    let mut world = World::new();
    let car = part(
        &mut world,
        vec![
            ("Size", vector(4.0, 2.0, 8.0)),
            ("Position", vector(10.0, 1.0, 0.0)),
        ],
    );
    let light = world.create(ClassName::SpotLight).unwrap();
    world.set_parent(light, Some(car)).unwrap();
    world
        .set_property(light, "SitsOnPart", Value::Bool(false))
        .unwrap();
    // A headlight: on the car's front, pointing ahead along -Z.
    world
        .set_property(light, "Position", vector(1.5, 0.0, -4.1))
        .unwrap();
    world
        .set_property(light, "Orientation", vector(90.0, 0.0, 0.0))
        .unwrap();
    let lit = |world: &World| build_draw_list(world, &Assets::default(), camera()).lights[0];
    let light_now = lit(&world);
    assert!(
        light_now
            .position
            .abs_diff_eq(Vec3::new(11.5, 1.0, -4.1), 1e-4),
        "{}",
        light_now.position
    );
    let beam = light_now.cone.unwrap().direction;
    assert!(beam.abs_diff_eq(Vec3::NEG_Z, 1e-5), "{beam}");
    let marker = &light_markers(&world)[0];
    assert_eq!(marker.part, Some(car));
    assert!(marker.offset, "it has an icon of its own");

    // The car turns a quarter and moves: the light goes with it.
    world
        .set_property(car, "Position", vector(0.0, 1.0, 20.0))
        .unwrap();
    world
        .set_property(car, "Orientation", vector(0.0, 90.0, 0.0))
        .unwrap();
    let moved = lit(&world);
    assert!(
        moved.position.abs_diff_eq(Vec3::new(-4.1, 1.0, 18.5), 1e-4),
        "{}",
        moved.position
    );
    let beam = moved.cone.unwrap().direction;
    assert!(beam.abs_diff_eq(Vec3::NEG_X, 1e-5), "{beam}");

    // Sitting on the part again (the default), it's on top as ever, and
    // only then does the part glow as its fixture.
    let glows = |world: &World| {
        build_draw_list(world, &Assets::default(), camera())
            .items
            .iter()
            .any(|item| item.material.emissive != [0.0; 3])
    };
    assert!(!glows(&world), "a headlight doesn't light the car up");
    world
        .set_property(light, "SitsOnPart", Value::Bool(true))
        .unwrap();
    assert!((lit(&world).position - Vec3::new(0.0, 2.05, 20.0)).length() < 1e-4);
    assert!(!light_markers(&world)[0].offset);
    assert!(glows(&world));
}

#[test]
fn a_lights_temperature_tints_the_light_it_gives() {
    let mut world = World::new();
    let light = world.create(ClassName::PointLight).unwrap();
    world.set_parent(light, Some(world.workspace())).unwrap();
    let color =
        |world: &World| build_draw_list(world, &Assets::default(), camera()).lights[0].color;
    assert_eq!(color(&world), [1.0; 3], "6500 K is white");
    world
        .set_property(light, "Temperature", Value::Number(2700.0))
        .unwrap();
    let warm = color(&world);
    assert!(warm[0] > warm[1] && warm[1] > warm[2], "{warm:?}");
    assert_eq!(
        light_markers(&world)[0].color,
        warm,
        "its gizmo shows it too"
    );
}

#[test]
fn a_rect_light_in_a_part_sits_on_the_face_it_looks_out_of() {
    let mut world = World::new();
    let panel = part(
        &mut world,
        vec![
            ("Size", vector(4.0, 1.0, 2.0)),
            ("Position", vector(0.0, 10.0, 0.0)),
        ],
    );
    let light = world.create(ClassName::RectLight).unwrap();
    world.set_parent(light, Some(panel)).unwrap();
    let list = build_draw_list(&world, &Assets::default(), camera());
    let lit = list.lights[0];
    // Down out of its bottom, a hair below it, and as big as it says.
    assert!(
        (lit.position - Vec3::new(0.0, 9.45, 0.0)).length() < 1e-4,
        "{}",
        lit.position
    );
    let area = lit.rect.unwrap();
    assert_eq!((area.direction, area.right), (Vec3::NEG_Y, Vec3::X));
    assert_eq!((area.width, area.height), (4.0, 4.0));
    assert!(lit.cone.is_none());
    // Facing along X, its width runs along Z.
    world
        .set_property(light, "Direction", vector(1.0, 0.0, 0.0))
        .unwrap();
    let list = build_draw_list(&world, &Assets::default(), camera());
    assert!((list.lights[0].position - Vec3::new(2.05, 10.0, 0.0)).length() < 1e-4);
    assert_eq!(list.lights[0].rect.unwrap().right, Vec3::Z);
}

#[test]
fn a_spot_lights_shadows_start_past_its_own_part() {
    let mut world = World::new();
    let lamp = part(&mut world, vec![("Size", vector(1.0, 2.0, 1.0))]);
    let light = world.create(ClassName::SpotLight).unwrap();
    world.set_parent(light, Some(lamp)).unwrap();
    let cone = |world: &World| {
        let list = build_draw_list(world, &Assets::default(), camera());
        list.lights[0].cone.unwrap()
    };
    assert_eq!(cone(&world).shadows, None, "off by default");

    world
        .set_property(light, "Shadows", Value::Bool(true))
        .unwrap();
    // The light sits 0.05 above the 2-unit lamp and points down through
    // it, so shadows start past the lamp's bottom.
    let near = cone(&world).shadows.unwrap().near;
    assert!((near - 2.1).abs() < 1e-4, "{near}");

    world
        .set_property(light, "Direction", vector(0.0, 1.0, 0.0))
        .unwrap();
    assert_eq!(cone(&world).shadows.unwrap().near, 0.0, "pointing away");
}

#[test]
fn a_point_lights_shadows_start_past_its_own_part_on_each_side() {
    let mut world = World::new();
    let lamp = part(&mut world, vec![("Size", vector(1.0, 2.0, 1.0))]);
    let light = world.create(ClassName::PointLight).unwrap();
    world.set_parent(light, Some(lamp)).unwrap();
    let shadows = |world: &World| {
        let list = build_draw_list(world, &Assets::default(), camera());
        list.lights[0].point_shadows
    };
    assert_eq!(shadows(&world), None, "off by default");

    world
        .set_property(light, "Shadows", Value::Bool(true))
        .unwrap();
    // The light sits 0.05 above the 2-unit lamp: below it the lamp
    // reaches 2.05 units, to each side half its width, and above it
    // not at all.
    let near = shadows(&world).unwrap().near;
    let expected = [0.55, 0.55, 0.0, 2.1, 0.55, 0.55];
    for (near, expected) in near.iter().zip(expected) {
        assert!((near - expected).abs() < 1e-4, "{near:?}");
    }

    // `ShadowStart` keeps what's nearer than it out on every side, and
    // the part's reach where that's farther.
    world
        .set_property(light, "ShadowStart", Value::Number(0.8))
        .unwrap();
    let near = shadows(&world).unwrap().near;
    let expected = [0.8, 0.8, 0.8, 2.1, 0.8, 0.8];
    for (near, expected) in near.iter().zip(expected) {
        assert!((near - expected).abs() < 1e-4, "{near:?}");
    }
}

#[test]
fn a_free_standing_lights_shadows_start_at_its_shadow_start() {
    let mut world = World::new();
    let point = world.create(ClassName::PointLight).unwrap();
    let spot = world.create(ClassName::SpotLight).unwrap();
    for light in [point, spot] {
        world.set_parent(light, Some(world.workspace())).unwrap();
        world
            .set_property(light, "Shadows", Value::Bool(true))
            .unwrap();
    }
    let nears = |world: &World| {
        let list = build_draw_list(world, &Assets::default(), camera());
        let point = list.lights.iter().find_map(|light| light.point_shadows);
        let spot = list.lights.iter().find_map(|light| light.cone?.shadows);
        (point.unwrap().near, spot.unwrap().near)
    };
    assert_eq!(
        nears(&world),
        ([0.0; 6], 0.0),
        "nothing kept out by default"
    );
    for light in [point, spot] {
        world
            .set_property(light, "ShadowStart", Value::Number(0.35))
            .unwrap();
    }
    assert_eq!(nears(&world), ([0.35; 6], 0.35));
    // A negative or broken start is none.
    world
        .set_property(point, "ShadowStart", Value::Number(-1.0))
        .unwrap();
    assert_eq!(nears(&world).0, [0.0; 6]);
}

#[test]
fn a_point_or_spot_lights_source_radius_sizes_its_bulb() {
    let mut world = World::new();
    let point = world.create(ClassName::PointLight).unwrap();
    let spot = world.create(ClassName::SpotLight).unwrap();
    let rect = world.create(ClassName::RectLight).unwrap();
    for light in [point, spot, rect] {
        world.set_parent(light, Some(world.workspace())).unwrap();
    }
    let radii = |world: &World| {
        let list = build_draw_list(world, &Assets::default(), camera());
        let mut radii: Vec<_> = list.lights.iter().map(|light| light.radius).collect();
        radii.sort_by(f32::total_cmp);
        radii
    };
    assert_eq!(radii(&world), [0.0; 3], "a point by default");
    world
        .set_property(point, "SourceRadius", Value::Number(0.25))
        .unwrap();
    world
        .set_property(spot, "SourceRadius", Value::Number(-1.0))
        .unwrap();
    assert_eq!(radii(&world), [0.0, 0.0, 0.25], "a negative radius is none");
}

#[test]
fn a_lamp_in_a_part_softens_its_shadows_by_the_parts_size() {
    let mut world = World::new();
    // A garden lantern's bulb (2026-12-30), and a lamp in a whole panel.
    let bulb = part(&mut world, vec![("Size", vector(0.146, 0.288, 0.146))]);
    let panel = part(&mut world, vec![("Size", vector(4.0, 0.5, 4.0))]);
    let (in_bulb, in_panel, free) = (
        world.create(ClassName::PointLight).unwrap(),
        world.create(ClassName::SpotLight).unwrap(),
        world.create(ClassName::PointLight).unwrap(),
    );
    world.set_parent(in_bulb, Some(bulb)).unwrap();
    world.set_parent(in_panel, Some(panel)).unwrap();
    world.set_parent(free, Some(world.workspace())).unwrap();
    let list = build_draw_list(&world, &Assets::default(), camera());
    let mut sizes: Vec<_> = list
        .lights
        .iter()
        .map(|light| (light.shadow_radius, light.radius))
        .collect();
    sizes.sort_by(|a, b| a.0.total_cmp(&b.0));
    // Half the narrowest side, at most 0.3 across; the bulb's radius
    // (how it lights) stays a point's.
    assert_eq!(sizes.len(), 3);
    assert_eq!(sizes[0], (0.0, 0.0), "a free-standing lamp stays hard");
    assert!((sizes[1].0 - 0.073).abs() < 1e-4, "{sizes:?}");
    assert!((sizes[2].0 - 0.15).abs() < 1e-4, "{sizes:?}");
    assert!(sizes.iter().all(|size| size.1 == 0.0), "{sizes:?}");
}

fn examples() -> std::path::PathBuf {
    std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../samples/projects")
}

#[test]
fn a_mesh_part_hands_over_its_models_simpler_copies_with_an_id_of_its_own() {
    let mut world = World::new();
    let helmet = "assets/models/DamagedHelmet/DamagedHelmet.glb";
    let (a, b) = (mesh_part(&mut world, helmet), mesh_part(&mut world, helmet));
    let assets = Assets::new(examples().join("pbr"));
    let list = build_draw_list(&world, &assets, camera());
    assert_eq!(list.items.len(), 2);
    let [first, second] = [&list.items[0], &list.items[1]];
    assert_ne!(first.id, 0);
    assert_ne!(first.id, second.id, "each part keeps its own level");
    let ids: Vec<u64> = list.items.iter().map(|item| item.id).collect();
    assert!(
        ids.contains(&draw_id(a)) && ids.contains(&draw_id(b)),
        "{ids:?}"
    );
    let Shape::Mesh(mesh) = &first.shape else {
        panic!("a mesh");
    };
    assert_eq!(mesh.lod_count(), 2);
    let triangles = |mesh: &dyn MeshSource| mesh.indices().len() / 3;
    let full = triangles(mesh.as_ref());
    let half = mesh.lod(1).unwrap();
    let quarter = mesh.lod(2).unwrap();
    assert!(triangles(half.as_ref()) <= full / 2, "{full}");
    assert!(triangles(quarter.as_ref()) <= full / 4, "{full}");
    assert_ne!(half.key(), mesh.key());
    assert_eq!(half.lod_count(), 0);
    assert!(mesh.lod(3).is_none() && half.lod(1).is_none());
}

#[test]
fn a_mesh_part_of_a_model_drawn_near_only_is_culled_past_its_distance() {
    use axcenity_assets::{Model, ModelMaterial, Primitive};
    let triangle = || {
        Primitive::new(
            vec![[0.0, 0.0, 0.0], [1.0, 0.0, 0.0], [0.0, 1.0, 0.0]],
            vec![[0.0, 0.0, 1.0]; 3],
            Vec::new(),
            vec![0, 1, 2],
            ModelMaterial::default(),
        )
    };
    let assets = Assets::default();
    let mut near = Model::from_primitives(vec![triangle()]).unwrap();
    near.drawn_within = 20.0;
    assets.insert(":runtime/near.glb", near);
    assets.insert(
        ":runtime/any.glb",
        Model::from_primitives(vec![triangle()]).unwrap(),
    );
    let mut world = World::new();
    mesh_part(&mut world, ":runtime/near.glb");
    let list = build_draw_list(&world, &assets, camera());
    assert_eq!(list.items.len(), 1);
    assert_eq!(list.items[0].cull_distance, 20.0);
    let mut world = World::new();
    mesh_part(&mut world, ":runtime/any.glb");
    let list = build_draw_list(&world, &assets, camera());
    assert_eq!(list.items[0].cull_distance, 0.0, "drawn at any distance");
    // A part's own `DrawDistance`, alone or nearer than its model's.
    let mut world = World::new();
    let part = mesh_part(&mut world, ":runtime/any.glb");
    world
        .set_property(part, "DrawDistance", Value::Number(200.0))
        .unwrap();
    let list = build_draw_list(&world, &assets, camera());
    assert_eq!(list.items[0].cull_distance, 200.0);
    let mut world = World::new();
    let part = mesh_part(&mut world, ":runtime/near.glb");
    world
        .set_property(part, "DrawDistance", Value::Number(200.0))
        .unwrap();
    let list = build_draw_list(&world, &assets, camera());
    assert_eq!(list.items[0].cull_distance, 20.0, "the model's nearer");
    world
        .set_property(part, "DrawDistance", Value::Number(5.0))
        .unwrap();
    let list = build_draw_list(&world, &assets, camera());
    assert_eq!(list.items[0].cull_distance, 5.0, "the part's nearer");
}

fn csg_assets() -> Assets {
    Assets::new(std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../samples/projects/csg"))
}

#[test]
fn a_negated_part_is_drawn_pink_and_see_through() {
    let mut world = World::new();
    let part = world.create(ClassName::NegateOperation).unwrap();
    world.set_parent(part, Some(world.workspace())).unwrap();
    let item = only_item_with(&world, &Assets::default());
    assert_eq!(item.shape, Shape::Block);
    assert_eq!(item.material.opacity, NEGATE_OPACITY);
    let [r, g, b] = item.material.base_color;
    assert!(r > g && b > g, "pink: {:?}", item.material.base_color);
}

#[test]
fn a_union_draws_its_model_and_not_the_parts_inside_it() {
    let mut world = World::new();
    let union = mesh_part(&mut world, "assets/models/Doorway.union.glb");
    // Swapped for a UnionOperation with the same properties.
    let doorway = world.create(ClassName::UnionOperation).unwrap();
    for (name, value) in world
        .get(union)
        .unwrap()
        .properties()
        .map(|(n, v)| (n, v.clone()))
        .collect::<Vec<_>>()
    {
        if world.get(doorway).unwrap().property(name).is_some() {
            world.set_property(doorway, name, value).unwrap();
        }
    }
    world.set_parent(union, None).unwrap();
    world.set_parent(doorway, Some(world.workspace())).unwrap();
    let wall = world.create(ClassName::Part).unwrap();
    world.set_parent(wall, Some(doorway)).unwrap();

    let assets = csg_assets();
    let list = build_draw_list(&world, &assets, camera());
    // One item per look: the wall's and the doorway's sides.
    assert_eq!(list.items.len(), 2);
    assert!(
        list.items
            .iter()
            .all(|item| matches!(item.shape, Shape::Mesh(_)))
    );
    let colors: Vec<[f32; 3]> = list.items.iter().map(|i| i.material.base_color).collect();
    assert_ne!(colors[0], colors[1]);

    // UsePartColor paints it all in its Color.
    world
        .set_property(doorway, "UsePartColor", Value::Bool(true))
        .unwrap();
    world
        .set_property(
            doorway,
            "Color",
            Value::Color3(axcenity_core::Color3::new(0.0, 1.0, 0.0)),
        )
        .unwrap();
    let list = build_draw_list(&world, &assets, camera());
    for item in &list.items {
        assert_eq!(item.material.base_color, [0.0, 1.0, 0.0]);
    }
}

#[test]
fn a_model_material_marked_skin_draws_with_skin_shading_and_its_defined_normal_map() {
    use axcenity_assets::{Image, ModelMaterial, ModelShading};
    use axcenity_render::Shading;
    let map = |byte: u8| Arc::new(Image::new(1, 1, vec![byte, 128, 255, 255]));
    let skin = ModelMaterial {
        name: "Skin".into(),
        normal_texture: Some(map(100)),
        defined_normal_texture: Some(map(160)),
        shading: ModelShading::Skin,
        ..ModelMaterial::default()
    };
    let drawn = materials::model_material(&skin);
    let Shading::Skin(shading) = &drawn.shading else {
        panic!("not skin: {:?}", drawn.shading);
    };
    assert_eq!((shading.scatter, shading.normal_blend), (1.0, 0.0));
    let defined = shading.defined_normal.as_ref().expect("its defined map");
    assert_eq!(&defined.rgba()[..4], &[160, 128, 255, 255]);
    assert!(drawn.maps.normal.is_some(), "its own (smooth) map");

    // Unmarked, it is standard, and a stray defined map is left out.
    let standard = materials::model_material(&ModelMaterial {
        shading: ModelShading::Standard,
        ..skin
    });
    assert!(matches!(standard.shading, Shading::Standard));
}

#[test]
fn a_skin_models_makeup_and_marking_masks_reach_the_renderer_all_off() {
    use axcenity_assets::{Image, ModelMaterial, ModelShading};
    use axcenity_render::Shading;
    let map = |byte: u8| Arc::new(Image::new(1, 1, vec![byte, 128, 255, 255]));
    let skin = ModelMaterial {
        name: "Skin".into(),
        base_color_texture: Some(map(200)),
        shading: ModelShading::Skin,
        skin_masks: vec![map(1), map(2), map(3)],
        ..ModelMaterial::default()
    };
    let drawn = materials::model_material(&skin);
    let Shading::Skin(shading) = &drawn.shading else {
        panic!("not skin: {:?}", drawn.shading);
    };
    let layers = shading.layers.as_ref().expect("its masks");
    let firsts: Vec<u8> = layers.masks.iter().map(|mask| mask.rgba()[0]).collect();
    assert_eq!(firsts, [1, 2, 3], "in order");
    assert!(layers.makeup.iter().all(|layer| layer.opacity == 0.0));
    assert_eq!((layers.freckles.amount, layers.scar), (0.0, 0.0));
    // Without masks, none; and an appearance replaces the maps they go
    // with, so it leaves them out.
    let bare = materials::model_material(&ModelMaterial {
        skin_masks: Vec::new(),
        ..skin.clone()
    });
    assert!(matches!(&bare.shading, Shading::Skin(s) if s.layers.is_none()));
    let mut world = World::new();
    let appearance = world.create(ClassName::SurfaceAppearance).unwrap();
    let covered =
        materials::surface_material(&skin, world.get(appearance).unwrap(), &example_assets());
    assert!(matches!(&covered.shading, Shading::Skin(s) if s.layers.is_none()));
}

#[test]
fn a_surface_appearance_on_skin_leaves_out_the_files_defined_normal_map() {
    use axcenity_assets::{Image, ModelMaterial, ModelShading};
    use axcenity_render::Shading;
    let map = |byte: u8| Arc::new(Image::new(1, 1, vec![byte, 128, 255, 255]));
    let skin = ModelMaterial {
        name: "Skin".into(),
        normal_texture: Some(map(100)),
        defined_normal_texture: Some(map(160)),
        shading: ModelShading::Skin,
        ..ModelMaterial::default()
    };
    // An appearance replaces the file's maps (its own normal map or
    // none): the file's defined map belongs to the file's own, so blending
    // it into the appearance's would mix two unrelated maps.
    let mut world = World::new();
    let appearance = world.create(ClassName::SurfaceAppearance).unwrap();
    let drawn =
        materials::surface_material(&skin, world.get(appearance).unwrap(), &example_assets());
    let Shading::Skin(shading) = &drawn.shading else {
        panic!("still skin: {:?}", drawn.shading);
    };
    assert!(shading.defined_normal.is_none(), "no defined map");
}

#[test]
fn a_model_material_marked_hair_draws_with_hair_shading_and_its_atlas_maps() {
    use axcenity_assets::{Image, ModelMaterial, ModelShading};
    use axcenity_render::Shading;
    let map = |byte: u8| Arc::new(Image::new(1, 1, vec![byte, 128, 255, 255]));
    let hair = ModelMaterial {
        name: "Hair".into(),
        base_color_texture: Some(map(200)),
        hair_data_texture: Some(map(10)),
        hair_flow_texture: Some(map(20)),
        shading: ModelShading::Hair,
        alpha_mode: axcenity_assets::AlphaMode::Mask { cutoff: 0.5 },
        ..ModelMaterial::default()
    };
    let drawn = materials::model_material(&hair);
    let Shading::Hair(shading) = &drawn.shading else {
        panic!("not hair: {:?}", drawn.shading);
    };
    assert_eq!(shading.data.as_ref().map(|t| t.rgba()[0]), Some(10));
    assert_eq!(shading.flow.as_ref().map(|t| t.rgba()[0]), Some(20));
    assert!(!shading.shell, "loose cards unless marked");
    assert_eq!(drawn.alpha_cutoff, 0.5, "a cut-out card");
    // Marked a shell over the head (review fixes 2).
    let shell = materials::model_material(&ModelMaterial {
        hair_shell: true,
        ..hair.clone()
    });
    assert!(matches!(&shell.shading, Shading::Hair(h) if h.shell));
    // An appearance replaces the colour map the atlas's maps go with.
    let mut world = World::new();
    let appearance = world.create(ClassName::SurfaceAppearance).unwrap();
    let covered =
        materials::surface_material(&hair, world.get(appearance).unwrap(), &example_assets());
    assert!(matches!(&covered.shading, Shading::Hair(h) if h.data.is_none() && h.flow.is_none()));
}

#[test]
fn a_model_material_marked_cloth_draws_its_khr_sheen_and_anisotropy() {
    use axcenity_assets::{Anisotropy, ModelMaterial, ModelShading, Sheen};
    use axcenity_render::Shading;
    let cloth = ModelMaterial {
        name: "Shirt".into(),
        shading: ModelShading::Cloth,
        sheen: Some(Sheen {
            colour: [0.5, 0.25, 1.0],
            roughness: 0.3,
        }),
        anisotropy: Some(Anisotropy {
            strength: 0.6,
            rotation: 1.5,
        }),
        ..ModelMaterial::default()
    };
    let drawn = materials::model_material(&cloth);
    let Shading::Cloth(shading) = &drawn.shading else {
        panic!("not cloth: {:?}", drawn.shading);
    };
    // The sheen's colour as sRGB, as draw lists take colours.
    let srgb = materials::srgb([0.5, 0.25, 1.0]);
    assert_eq!(shading.sheen_colour, srgb);
    assert_eq!(
        (
            shading.sheen_roughness,
            shading.anisotropy,
            shading.anisotropy_rotation
        ),
        (0.3, 0.6, 1.5)
    );
    // No extensions: no sheen, no anisotropy (Standard's light).
    let plain = materials::model_material(&ModelMaterial {
        sheen: None,
        anisotropy: None,
        ..cloth.clone()
    });
    assert!(
        matches!(&plain.shading, Shading::Cloth(c) if c.sheen_colour == [0.0; 3] && c.anisotropy == 0.0)
    );
    // The same file's sheen on a Standard material is ignored.
    let standard = materials::model_material(&ModelMaterial {
        shading: ModelShading::Standard,
        ..cloth
    });
    assert!(matches!(standard.shading, Shading::Standard));
}

#[test]
fn only_a_material_marked_foliage_data_hands_its_colours_on_as_a_plants_data() {
    use axcenity_assets::{Model, ModelMaterial, Primitive};
    let triangle = |foliage_data: bool| {
        let mut primitive = Primitive::new(
            vec![[0.0, 0.0, 0.0], [1.0, 0.0, 0.0], [0.0, 1.0, 0.0]],
            vec![[0.0, 0.0, 1.0]; 3],
            Vec::new(),
            vec![0, 1, 2],
            ModelMaterial {
                foliage_data,
                ..ModelMaterial::default()
            },
        );
        primitive.colors = vec![[0.5, 0.25, 0.75, 1.0]; 3];
        primitive
    };
    let model = Arc::new(Model::from_primitives(vec![triangle(true), triangle(false)]).unwrap());
    let foliage: Vec<usize> = model_pieces(&model)
        .iter()
        .map(|piece| match &piece.shape {
            Shape::Mesh(mesh) => mesh.foliage().len(),
            _ => unreachable!("a model's pieces are meshes"),
        })
        .collect();
    assert_eq!(foliage, [3, 0]);
}

#[test]
fn a_models_stand_in_takes_the_place_of_its_pieces_by_material_and_covers_the_rest() {
    use axcenity_assets::{Model, ModelMaterial, Primitive};
    let triangle = |material: &str, foliage_data: bool| {
        let mut primitive = Primitive::new(
            vec![[0.0, 0.0, 0.0], [1.0, 0.0, 0.0], [0.0, 1.0, 0.0]],
            vec![[0.0, 0.0, 1.0]; 3],
            Vec::new(),
            vec![0, 1, 2],
            ModelMaterial {
                name: material.to_owned(),
                foliage_data,
                ..ModelMaterial::default()
            },
        );
        primitive.colors = vec![[0.5, 0.25, 0.75, 1.0]; 3];
        primitive
    };
    let stand_ins = |model: &Arc<Model>| -> Vec<Option<(bool, u64)>> {
        model_pieces(model)
            .iter()
            .map(|piece| match &piece.shape {
                Shape::Mesh(mesh) => match mesh.stand_in() {
                    StandIn::Own => None,
                    StandIn::Mesh(stand_in) => Some((false, stand_in.key())),
                    StandIn::Covered(by) => Some((true, by.key())),
                },
                _ => unreachable!("a model's pieces are meshes"),
            })
            .collect()
    };
    // A generated tree: its base, bark and leaves, and a stand-in of bark
    // (the base joined to it) and leaves.
    let mut tree = Model::from_primitives(vec![
        triangle("TrunkBase", true),
        triangle("Bark", true),
        triangle("Leaves", true),
    ])
    .unwrap();
    let proxy = vec![triangle("Bark", true), triangle("Leaves", true)];
    let (bark, leaves) = (proxy[0].key(), proxy[1].key());
    tree.proxy = proxy;
    let tree = Arc::new(tree);
    assert_eq!(
        stand_ins(&tree),
        [
            Some((true, bark)),
            Some((false, bark)),
            Some((false, leaves))
        ]
    );
    // The stand-in is the proxy's own mesh, with its foliage data.
    let pieces = model_pieces(&tree);
    let Shape::Mesh(leaf_piece) = &pieces[2].shape else {
        unreachable!()
    };
    let StandIn::Mesh(stand_in) = leaf_piece.stand_in() else {
        panic!("the leaves have a stand-in")
    };
    assert_eq!(stand_in.foliage().len(), 3);
    assert_eq!(stand_in.lod_count(), 0);
    assert!(matches!(stand_in.stand_in(), StandIn::Own));
    // A stand-in whose material matches none takes the first piece left.
    let mut rock = Model::from_primitives(vec![triangle("Rock", false)]).unwrap();
    rock.proxy = vec![triangle("Other", false)];
    let key = rock.proxy[0].key();
    assert_eq!(stand_ins(&Arc::new(rock)), [Some((false, key))]);
    // No stand-in: each piece is its own.
    let plain = Arc::new(Model::from_primitives(vec![triangle("Rock", false)]).unwrap());
    assert_eq!(stand_ins(&plain), [None]);
}

#[test]
fn a_model_material_with_a_built_in_look_draws_its_textures() {
    use axcenity_assets::ModelMaterial;
    // A Brick part's fracture pieces name their look; it brings Brick's
    // textures, as the part had.
    let brick = materials::model_material(&ModelMaterial {
        surface: "Brick".into(),
        uv_scale: [0.125; 2],
        ..ModelMaterial::default()
    });
    assert!(brick.base_color_texture.is_some());
    assert_eq!(brick.uv_scale, [0.125; 2]);
    // Plastic has no textures, and a material without a look keeps none.
    for surface in ["Plastic", ""] {
        let plain = materials::model_material(&ModelMaterial {
            surface: surface.into(),
            ..ModelMaterial::default()
        });
        assert!(plain.base_color_texture.is_none(), "{surface:?}");
    }
}

/// The human base's eyes (`assets/characters/human/eyes.py`) are wet:
/// opaque and smooth, so the iris and the white reflect the sky and the
/// lamps alike. Nothing is drawn over the iris: a clear cornea there (at
/// opacity 0 it wasn't drawn at all; at 0.01 it was) showed as a grey
/// film ending in a hard edge at the rougher white.
#[test]
fn the_human_bases_eyes_are_wet_with_no_film_over_the_iris() {
    use axcenity_assets::{ModelFormat, Pick, load_models};
    use std::path::Path;

    let human = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets/characters/human");
    for file in ["HumanParts.glb", "Humanoid.glb"] {
        let bytes = std::fs::read(human.join(file)).unwrap();
        let picks = [Pick::Objects(vec!["AxcenityHuman/Eyes".to_owned()])];
        let models = load_models(&bytes, Path::new("."), ModelFormat::Gltf, &picks).unwrap();
        let names: Vec<&str> = models[0]
            .primitives
            .iter()
            .map(|p| p.material.name.as_str())
            .collect();
        assert_eq!(names, ["Eyes"], "{file}");
        let drawn = materials::model_material(&models[0].primitives[0].material);
        assert_eq!(
            (drawn.opacity, drawn.alpha_cutoff),
            (1.0, 0.0),
            "{file}: opaque"
        );
        assert!(
            drawn.roughness <= 0.2,
            "{file}: roughness {}",
            drawn.roughness
        );
    }
}

/// The polo shirt's hem (`assets/characters/human/garment_edges.py`) has
/// no ledge facing the sky: its band's top edge faced straight up where
/// the cloth round it faces out, and the engine lit it as a white line
/// along the hem (Paul, 2026-12-23). No corner in the bottom tenth of the
/// shirt faces straight up now (69 did; the model's fit leans the rest a
/// little).
#[test]
fn the_polo_shirts_hem_has_no_ledge_facing_the_sky() {
    use axcenity_assets::{ModelFormat, Pick, load_models};
    use std::path::Path;

    let file = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../assets/characters/human/wardrobe/polo-t-shirt/PoloTShirt.glb");
    let bytes = std::fs::read(file).unwrap();
    let models = load_models(&bytes, Path::new("."), ModelFormat::Gltf, &[Pick::Whole]).unwrap();
    let primitive = &models[0].primitives[0];
    let (low, high) = primitive
        .positions
        .iter()
        .fold((f32::MAX, f32::MIN), |(low, high), p| {
            (low.min(p[1]), high.max(p[1]))
        });
    let hem = low + (high - low) * 0.1;
    let facing_up = primitive
        .positions
        .iter()
        .zip(&primitive.normals)
        .filter(|(p, n)| p[1] < hem && n[1] > 0.9)
        .count();
    assert_eq!(facing_up, 0);
}

#[test]
fn in_physical_light_units_lamps_shine_by_lumens_and_the_sun_by_its_lux() {
    use axcenity_core::photometry::brightness_for_lumens;
    let mut world = World::new();
    let light = world.create(ClassName::PointLight).unwrap();
    world.set_parent(light, Some(world.workspace())).unwrap();
    world
        .set_property(light, "Brightness", Value::Number(2.0))
        .unwrap();
    world
        .set_property(light, "Lumens", Value::Number(1600.0))
        .unwrap();
    let list = build_draw_list(&world, &Assets::default(), camera());
    assert_eq!(list.lights[0].brightness, 2.0);
    let artistic_sun = list.sun.intensity;
    let lighting = world.lighting();
    world
        .set_property(
            lighting,
            "LightUnits",
            Value::EnumItem(axcenity_core::EnumItem {
                enum_name: "LightUnits".to_owned(),
                item: "Physical".to_owned(),
            }),
        )
        .unwrap();
    // The default lux is the sun as it was.
    let list = build_draw_list(&world, &Assets::default(), camera());
    let expected = brightness_for_lumens(ClassName::PointLight, 1600.0) as f32;
    assert!((list.lights[0].brightness - expected).abs() < 1e-9);
    assert!((list.sun.intensity - artistic_sun).abs() < 1e-6);
    // Half the lux, half the sun.
    world
        .set_property(lighting, "SunIlluminance", Value::Number(50_000.0))
        .unwrap();
    let list = build_draw_list(&world, &Assets::default(), camera());
    assert!(
        (list.sun.intensity - artistic_sun / 2.0).abs() < 1e-5,
        "{} then {}",
        artistic_sun,
        list.sun.intensity
    );
}

#[test]
fn an_instances_box_is_its_parts_own_or_round_every_part_inside_it() {
    let mut world = World::new();
    let a = part(&mut world, vec![("Position", vector(0.0, 1.0, 0.0))]);
    let b = part(&mut world, vec![("Position", vector(4.0, 1.0, 0.0))]);
    let own = instance_box(&world, a).unwrap();
    assert!(
        own.transform_point3(Vec3::ZERO)
            .abs_diff_eq(Vec3::new(0.0, 1.0, 0.0), 1e-5)
    );
    let model = world.create(ClassName::Model).unwrap();
    world.set_parent(model, Some(world.workspace())).unwrap();
    world.set_parent(a, Some(model)).unwrap();
    world.set_parent(b, Some(model)).unwrap();
    let both = instance_box(&world, model).unwrap();
    let (size, _, middle) = both.to_scale_rotation_translation();
    assert!(
        middle.abs_diff_eq(Vec3::new(2.0, 1.0, 0.0), 1e-4),
        "{middle}"
    );
    let one = own.to_scale_rotation_translation().0;
    assert!((size.x - (4.0 + one.x)).abs() < 1e-4, "{size} {one}");
    let empty = world.create(ClassName::Folder).unwrap();
    assert!(instance_box(&world, empty).is_none());
}

#[test]
fn plain_parts_carry_their_id_only_when_labelled_for_a_capture() {
    let mut world = World::new();
    let block = part(&mut world, vec![]);
    let assets = Assets::default();
    let ids = |cache: &mut TerrainCache| -> Vec<u64> {
        build_draw_list_posed(&world, &assets, camera(), &Poses::new(), cache)
            .items
            .iter()
            .map(|item| item.id)
            .collect()
    };
    assert_eq!(ids(&mut TerrainCache::new()), [0], "no ID by default");
    let mut labelled = TerrainCache::new();
    labelled.label_parts = true;
    assert_eq!(ids(&mut labelled), [item_id(block)]);
}

#[test]
fn a_model_materials_height_map_reaches_the_renderer_with_its_depth() {
    use axcenity_assets::{Channel, ChannelTexture, Image, ModelMaterial};
    let map = Arc::new(Image::new(1, 1, vec![90, 90, 90, 255]));
    let rock = ModelMaterial {
        name: "Rock".into(),
        height_texture: Some(ChannelTexture::new(map, Channel::Red)),
        parallax_depth: 0.08,
        ..ModelMaterial::default()
    };
    let drawn = materials::model_material(&rock);
    assert!(drawn.maps.height.is_some());
    assert_eq!(drawn.maps.parallax_depth, 0.08);
    // Without one, nothing is drawn as depth.
    let flat = materials::model_material(&ModelMaterial::default());
    assert!(flat.maps.height.is_none());
}
