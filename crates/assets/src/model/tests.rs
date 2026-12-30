use super::*;

/// The example project's model: a square pyramid 4 wide and 3 tall,
/// with a checkered texture, all embedded in one `.gltf` file.
fn example_folder() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../samples/projects/mesh/assets/models")
}

fn example_bytes() -> Vec<u8> {
    std::fs::read(example_folder().join("pyramid.gltf")).unwrap()
}

#[test]
fn a_fluttering_material_is_a_leaf_unless_it_says_otherwise() {
    let of = |text: &str| {
        let raw = serde_json::value::RawValue::from_string(text.to_owned()).unwrap();
        super::wind_of(&Some(raw))
    };
    assert_eq!(
        of(r#"{"axcenity_flutter":0.2}"#).translucency,
        super::LEAF_TRANSLUCENCY
    );
    let opaque = of(r#"{"axcenity_flutter":0.2,"axcenity_translucency":0}"#);
    assert_eq!(opaque.translucency, 0.0);
    assert_eq!(of(r#"{"axcenity_sway":0.1}"#).translucency, 0.0);
    assert_eq!(of(r#"{"axcenity_translucency":3}"#).translucency, 1.0);
}

#[test]
fn a_material_is_as_retroreflective_as_its_extras_say() {
    let of = |text: &str| {
        let raw = serde_json::value::RawValue::from_string(text.to_owned()).unwrap();
        super::retroreflection_of(&Some(raw))
    };
    assert_eq!(of(r#"{"axcenity_retroreflection":0.6}"#), 0.6);
    assert_eq!(of(r#"{"axcenity_retroreflection":4}"#), 1.0);
    assert_eq!(of(r#"{"axcenity_retroreflection":-1}"#), 0.0);
    assert_eq!(of(r#"{"axcenity_retroreflection":"bright"}"#), 0.0);
    assert_eq!(of(r#"{"axcenity_sway":0.1}"#), 0.0);
    assert_eq!(super::retroreflection_of(&None), 0.0);
}

#[test]
fn leaves_are_known_by_their_wind_their_light_or_a_cut_outs_name() {
    let of = |text: &str| {
        let raw = serde_json::value::RawValue::from_string(text.to_owned()).unwrap();
        super::wind_of(&Some(raw))
    };
    assert!(of(r#"{"axcenity_flutter":0.2}"#).is_leaf());
    assert!(of(r#"{"axcenity_foliage":true}"#).is_leaf());
    assert!(!of(r#"{"axcenity_sway":0.1}"#).is_leaf());
    let named = |name: &str, alpha_mode| super::ModelMaterial {
        name: name.to_owned(),
        alpha_mode,
        ..super::ModelMaterial::default()
    };
    let cut_out = super::AlphaMode::Mask { cutoff: 0.5 };
    assert!(named("Oak_Leaves", cut_out).is_leaf());
    assert!(named("pine needles", cut_out).is_leaf());
    assert!(!named("Oak_Leaves", super::AlphaMode::Opaque).is_leaf());
    assert!(!named("Fence", cut_out).is_leaf());
    assert!(!super::ModelMaterial::default().is_leaf());
}

#[test]
fn a_gltf_materials_extras_say_it_is_skin_and_name_its_defined_normal_map() {
    let of = |text: &str| {
        let raw = serde_json::value::RawValue::from_string(text.to_owned()).unwrap();
        super::shading_of(&Some(raw))
    };
    assert_eq!(
        of(r#"{"axcenity_shading": "skin", "axcenity_defined_normal": {"index": 3}}"#),
        (ModelShading::Skin, Some(3))
    );
    assert_eq!(
        of(r#"{"axcenity_shading": "skin"}"#),
        (ModelShading::Skin, None)
    );
    // A defined map only means something on skin; an unknown model (a
    // newer file's "eye", say) draws as standard.
    assert_eq!(
        of(r#"{"axcenity_defined_normal": {"index": 3}}"#),
        (ModelShading::Standard, None)
    );
    assert_eq!(
        of(r#"{"axcenity_shading": "eye"}"#),
        (ModelShading::Standard, None)
    );
    assert_eq!(
        of(r#"{"axcenity_shading": 7, "axcenity_sway": 0.2}"#),
        (ModelShading::Standard, None)
    );
    assert_eq!(super::shading_of(&None), (ModelShading::Standard, None));
}

/// A skin names its makeup and marking masks (ADR-0042): three textures,
/// in order, or none.
#[test]
fn a_skins_extras_name_its_three_layer_masks() {
    let of = |text: &str| {
        let raw = serde_json::value::RawValue::from_string(text.to_owned()).unwrap();
        super::skin_masks_of(&Some(raw))
    };
    assert_eq!(
        of(r#"{"axcenity_shading": "skin",
              "axcenity_skin_masks": [{"index": 4}, {"index": 6}, {"index": 5}]}"#),
        vec![4, 6, 5]
    );
    // Two or four: a file this version can't read the layout of.
    assert!(
        of(r#"{"axcenity_shading": "skin", "axcenity_skin_masks": [{"index": 4}, {"index": 6}]}"#)
            .is_empty()
    );
    assert!(of(r#"{"axcenity_shading": "skin", "axcenity_skin_masks": 3}"#).is_empty());
    // Only skin has them.
    assert!(
        of(r#"{"axcenity_skin_masks": [{"index": 4}, {"index": 6}, {"index": 5}]}"#).is_empty()
    );
    assert!(super::skin_masks_of(&None).is_empty());
}

#[test]
fn the_example_pyramid_loads_fitted_into_the_unit_cube() {
    let model = load_model(&example_bytes(), &example_folder(), ModelFormat::Gltf).unwrap();
    assert_eq!(model.size, [4.0, 3.0, 4.0]);
    assert_eq!(model.primitives.len(), 1);
    let primitive = &model.primitives[0];
    assert_eq!(primitive.normals.len(), primitive.positions.len());
    assert_eq!(primitive.uvs.len(), primitive.positions.len());
    for corner in &primitive.positions {
        assert!(corner.iter().all(|c| c.abs() <= 0.5 + 1e-6), "{corner:?}");
    }
    // The apex and the 4 base corners.
    assert_eq!(model.hull_points.len(), 5);
    let texture = primitive.material.base_color_texture.as_ref().unwrap();
    assert_eq!(
        texture.rgba().len(),
        texture.width as usize * texture.height as usize * 4
    );
}

#[test]
fn each_load_is_a_different_model() {
    let a = load_model(&example_bytes(), &example_folder(), ModelFormat::Gltf).unwrap();
    let b = load_model(&example_bytes(), &example_folder(), ModelFormat::Gltf).unwrap();
    assert_ne!(a, b);
    assert_ne!(a.primitives[0].key(), b.primitives[0].key());
}

fn error(text: &str) -> String {
    load_model(text.as_bytes(), &example_folder(), ModelFormat::Gltf)
        .unwrap_err()
        .to_string()
}

#[test]
fn broken_files_give_errors_not_crashes() {
    assert!(error("not a model").contains("isn't a valid glTF file"));
    assert!(error("{}").contains("isn't a valid glTF file"));
    // Valid JSON, but the mesh points at an accessor that isn't there.
    // `gltf` panics while checking it, which is caught.
    let bad_accessor = r#"{ "asset": { "version": "2.0" },
        "meshes": [ { "primitives": [ { "attributes": { "POSITION": 7 } } ] } ] }"#;
    let bad_accessor = error(bad_accessor);
    assert!(
        bad_accessor.contains("isn't a valid glTF file") || bad_accessor == "the file is damaged",
        "{bad_accessor}"
    );
    // A model with nothing to draw.
    assert_eq!(
        error(r#"{ "asset": { "version": "2.0" } }"#),
        "it has no triangles to draw"
    );
}

#[test]
fn files_outside_the_folder_or_missing_are_named() {
    let using = |uri: &str| {
        format!(
            r#"{{ "asset": {{ "version": "2.0" }},
                "buffers": [ {{ "uri": "{uri}", "byteLength": 36 }} ] }}"#
        )
    };
    assert!(error(&using("../../secret.bin")).contains("`../../secret.bin`, which isn't inside"));
    assert!(error(&using("C:/secret.bin")).contains("isn't inside"));
    assert!(error(&using("%2e%2e/secret.bin")).contains("isn't inside"));
    assert!(error(&using("gone%20away.bin")).contains("`gone%20away.bin`, which isn't there"));
}

#[test]
fn formats_come_from_the_extension() {
    assert_eq!(
        ModelFormat::of(Path::new("a/chair.GLB")),
        Some(ModelFormat::Gltf)
    );
    assert_eq!(
        ModelFormat::of(Path::new("tree.gltf")),
        Some(ModelFormat::Gltf)
    );
    assert_eq!(
        ModelFormat::of(Path::new("Robot.Fbx")),
        Some(ModelFormat::Fbx)
    );
    assert_eq!(ModelFormat::of(Path::new("notes.txt")), None);
    assert_eq!(ModelFormat::of(Path::new("fbx")), None);
}

#[test]
fn uris_are_percent_decoded() {
    assert_eq!(
        percent_decode("my%20model.bin").as_deref(),
        Some("my model.bin")
    );
    assert_eq!(percent_decode("bad%2"), None);
    assert_eq!(percent_decode("bad%zz"), None);
}

#[test]
fn a_gltf_materials_maps_are_all_read() {
    let folder = std::env::temp_dir().join("axcenity-gltf-maps");
    let _ = std::fs::remove_dir_all(&folder);
    std::fs::create_dir_all(&folder).unwrap();
    // One triangle in the XY plane: positions, normals, then UVs.
    let floats: [f32; 24] = [
        0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0, 0.0, //
        0.0, 0.0, 1.0, 0.0, 0.0, 1.0, 0.0, 0.0, 1.0, //
        0.0, 1.0, 1.0, 1.0, 0.0, 0.0,
    ];
    let bytes: Vec<u8> = floats.iter().flat_map(|f| f.to_le_bytes()).collect();
    std::fs::write(folder.join("tri.bin"), bytes).unwrap();
    for name in ["color", "orm", "normal", "glow"] {
        std::fs::write(folder.join(format!("{name}.png")), checker_png()).unwrap();
    }
    let gltf = r#"{
        "asset": { "version": "2.0" },
        "buffers": [ { "uri": "tri.bin", "byteLength": 96 } ],
        "bufferViews": [
            { "buffer": 0, "byteOffset": 0, "byteLength": 36 },
            { "buffer": 0, "byteOffset": 36, "byteLength": 36 },
            { "buffer": 0, "byteOffset": 72, "byteLength": 24 }
        ],
        "accessors": [
            { "bufferView": 0, "componentType": 5126, "count": 3, "type": "VEC3",
              "min": [0, 0, 0], "max": [1, 1, 0] },
            { "bufferView": 1, "componentType": 5126, "count": 3, "type": "VEC3" },
            { "bufferView": 2, "componentType": 5126, "count": 3, "type": "VEC2" }
        ],
        "images": [ { "uri": "color.png" }, { "uri": "orm.png" },
                    { "uri": "normal.png" }, { "uri": "glow.png" } ],
        "textures": [ { "source": 0 }, { "source": 1 }, { "source": 2 }, { "source": 3 } ],
        "materials": [ {
            "name": "Rusty",
            "pbrMetallicRoughness": {
                "baseColorTexture": { "index": 0 },
                "metallicRoughnessTexture": { "index": 1 }
            },
            "normalTexture": { "index": 2, "scale": 0.5 },
            "occlusionTexture": { "index": 1, "strength": 0.7 },
            "emissiveTexture": { "index": 3, "texCoord": 1 }
        } ],
        "meshes": [ { "primitives": [ {
            "attributes": { "POSITION": 0, "NORMAL": 1, "TEXCOORD_0": 2 },
            "material": 0
        } ] } ]
    }"#;
    let model = load_model(gltf.as_bytes(), &folder, ModelFormat::Gltf).unwrap();
    let primitive = &model.primitives[0];
    let material = &primitive.material;
    assert_eq!(material.name, "Rusty");
    assert!(material.base_color_texture.is_some());
    assert_eq!(material.normal_scale, 0.5);
    // One "ORM" image: occlusion in red, roughness in green, metalness in blue.
    let orm = |map: &Option<ChannelTexture>| {
        let map = map.as_ref().unwrap();
        (map.channel, Arc::as_ptr(&map.image))
    };
    let (metal, image) = orm(&material.metalness_texture);
    assert_eq!(metal, Channel::Blue);
    assert_eq!(orm(&material.roughness_texture), (Channel::Green, image));
    assert_eq!(orm(&material.occlusion_texture), (Channel::Red, image));
    assert_eq!(material.occlusion_strength, 0.7);
    // Placed by another set of texture coordinates, so left out.
    assert!(material.emissive_texture.is_none());
    // Tangents point along U (+X here), with the texture's "up" along +Y.
    assert_eq!(primitive.tangents.len(), 3);
    for tangent in &primitive.tangents {
        assert!((Vec3::new(tangent[0], tangent[1], tangent[2]) - Vec3::X).length() < 1e-5);
        assert_eq!(tangent[3], 1.0);
    }
}

/// A glTF triangle whose base color texture has `transform` (its
/// `KHR_texture_transform`, as JSON) and whose material is `double_sided`.
fn transformed_triangle(name: &str, transform: &str, double_sided: bool) -> ModelMaterial {
    let folder = std::env::temp_dir().join(format!("axcenity-gltf-{name}"));
    let _ = std::fs::remove_dir_all(&folder);
    std::fs::create_dir_all(&folder).unwrap();
    let floats: [f32; 24] = [
        0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0, 0.0, //
        0.0, 0.0, 1.0, 0.0, 0.0, 1.0, 0.0, 0.0, 1.0, //
        0.0, 1.0, 1.0, 1.0, 0.0, 0.0,
    ];
    let bytes: Vec<u8> = floats.iter().flat_map(|f| f.to_le_bytes()).collect();
    std::fs::write(folder.join("tri.bin"), bytes).unwrap();
    std::fs::write(folder.join("leaf.png"), checker_png()).unwrap();
    let gltf = format!(
        r#"{{
        "asset": {{ "version": "2.0" }},
        "extensionsUsed": ["KHR_texture_transform"],
        "buffers": [ {{ "uri": "tri.bin", "byteLength": 96 }} ],
        "bufferViews": [
            {{ "buffer": 0, "byteOffset": 0, "byteLength": 36 }},
            {{ "buffer": 0, "byteOffset": 36, "byteLength": 36 }},
            {{ "buffer": 0, "byteOffset": 72, "byteLength": 24 }}
        ],
        "accessors": [
            {{ "bufferView": 0, "componentType": 5126, "count": 3, "type": "VEC3",
              "min": [0, 0, 0], "max": [1, 1, 0] }},
            {{ "bufferView": 1, "componentType": 5126, "count": 3, "type": "VEC3" }},
            {{ "bufferView": 2, "componentType": 5126, "count": 3, "type": "VEC2" }}
        ],
        "images": [ {{ "uri": "leaf.png" }} ],
        "textures": [ {{ "source": 0 }} ],
        "materials": [ {{
            "doubleSided": {double_sided},
            "pbrMetallicRoughness": {{
                "baseColorTexture": {{ "index": 0,
                    "extensions": {{ "KHR_texture_transform": {transform} }} }}
            }}
        }} ],
        "meshes": [ {{ "primitives": [ {{
            "attributes": {{ "POSITION": 0, "NORMAL": 1, "TEXCOORD_0": 2 }},
            "material": 0
        }} ] }} ]
    }}"#
    );
    let model = load_model(gltf.as_bytes(), &folder, ModelFormat::Gltf).unwrap();
    model.primitives[0].material.clone()
}

#[test]
fn a_gltf_texture_transform_and_double_sided_material_are_read() {
    let material = transformed_triangle(
        "transform",
        r#"{ "offset": [0.5, 0.25], "rotation": 0.3, "scale": [2, 3] }"#,
        true,
    );
    assert!(material.base_color_texture.is_some());
    assert_eq!(material.uv_scale, [2.0, 3.0]);
    assert_eq!(material.uv_rotation, 0.3);
    assert_eq!(material.uv_offset, [0.5, 0.25]);
    assert!(material.double_sided);

    // Without the extension or `doubleSided`: as before.
    let plain = transformed_triangle("no-transform", "{}", false);
    assert_eq!(
        (plain.uv_scale, plain.uv_rotation, plain.uv_offset),
        ([1.0, 1.0], 0.0, [0.0, 0.0])
    );
    assert!(!plain.double_sided);
    // A transform onto another coordinate set isn't for the set drawn.
    let elsewhere =
        transformed_triangle("other-set", r#"{ "scale": [2, 2], "texCoord": 1 }"#, false);
    assert_eq!(elsewhere.uv_scale, [1.0, 1.0]);
}

#[test]
fn data_uris_are_decoded() {
    assert_eq!(
        data_uri("data:application/octet-stream;base64,SGk="),
        Some(b"Hi".to_vec())
    );
    assert_eq!(data_uri("buffer.bin"), None);
}

#[test]
fn embedded_images_are_named_for_copying_out() {
    // The example pyramid's texture is in its data: URI buffer.
    let files = embedded_files(&example_bytes(), ModelFormat::Gltf).unwrap();
    assert_eq!(files.len(), 1);
    let (name, png) = &files[0];
    assert!(image::guess_format(png).is_ok(), "{name}");
    let model = load_model(&example_bytes(), &example_folder(), ModelFormat::Gltf).unwrap();
    let texture = model.primitives[0].material.base_color_texture.as_ref();
    assert_eq!(texture.unwrap().file, Some(format!("textures/{name}")));
}

#[test]
fn missing_normals_are_worked_out_facing_outward() {
    // One triangle in the XY plane, counter-clockwise seen from +Z.
    let normals = smooth_normals(
        &[[0.0, 0.0, 0.0], [1.0, 0.0, 0.0], [0.0, 1.0, 0.0]],
        &[0, 1, 2],
    );
    assert_eq!(normals, vec![[0.0, 0.0, 1.0]; 3]);
}

#[test]
fn a_files_own_lod1_object_is_the_simpler_copy_and_doesnt_size_the_model() {
    let folder = std::env::temp_dir().join("axcenity-gltf-lods");
    let _ = std::fs::remove_dir_all(&folder);
    std::fs::create_dir_all(&folder).unwrap();
    // A square in the XY plane (two triangles), then one triangle.
    let floats: [f32; 27] = [
        0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 1.0, 1.0, 0.0, //
        0.0, 0.0, 0.0, 1.0, 1.0, 0.0, 0.0, 1.0, 0.0, //
        0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0, 0.0,
    ];
    let bytes: Vec<u8> = floats.iter().flat_map(|f| f.to_le_bytes()).collect();
    std::fs::write(folder.join("rock.bin"), bytes).unwrap();
    // The copy is moved 5 along Z: if it counted, the model would be 5 deep.
    let gltf = r#"{
        "asset": { "version": "2.0" },
        "buffers": [ { "uri": "rock.bin", "byteLength": 108 } ],
        "bufferViews": [
            { "buffer": 0, "byteOffset": 0, "byteLength": 72 },
            { "buffer": 0, "byteOffset": 72, "byteLength": 36 }
        ],
        "accessors": [
            { "bufferView": 0, "componentType": 5126, "count": 6, "type": "VEC3",
              "min": [0, 0, 0], "max": [1, 1, 0] },
            { "bufferView": 1, "componentType": 5126, "count": 3, "type": "VEC3",
              "min": [0, 0, 0], "max": [1, 1, 0] }
        ],
        "meshes": [
            { "primitives": [ { "attributes": { "POSITION": 0 } } ] },
            { "primitives": [ { "attributes": { "POSITION": 1 } } ] }
        ],
        "nodes": [
            { "name": "Rock", "mesh": 0 },
            { "name": "Rock_LOD1", "mesh": 1, "translation": [0, 0, 5] }
        ],
        "scenes": [ { "nodes": [0, 1] } ],
        "scene": 0
    }"#;
    let model = load_model(gltf.as_bytes(), &folder, ModelFormat::Gltf).unwrap();
    assert_eq!(
        model.primitives.len(),
        1,
        "the copy isn't drawn as its own part"
    );
    assert_eq!(model.size, [1.0, 1.0, 0.0]);
    assert_eq!(model.hull_points.len(), 4);
    let full = &model.primitives[0];
    assert_eq!(full.indices.len(), 6);
    assert_eq!(full.lods.len(), 1, "the file's copy, not simplified ones");
    assert_eq!(full.lods[0].indices.len(), 3);
    // Placed by the full model's fit, so 5 units back is 5 units back.
    assert!(
        full.lods[0]
            .positions
            .iter()
            .all(|p| (p[2] - 5.0).abs() < 1e-5)
    );

    // Picking the full object by name brings its copy with it.
    let picked = load_models(
        gltf.as_bytes(),
        &folder,
        ModelFormat::Gltf,
        &[Pick::Objects(vec!["Rock".to_owned()])],
    )
    .unwrap();
    assert_eq!(picked[0].primitives.len(), 1);
    assert_eq!(picked[0].primitives[0].lods.len(), 1);
    assert_eq!(picked[0].primitives[0].lods[0].indices.len(), 3);
    let _ = std::fs::remove_dir_all(&folder);
}

/// Writes `rock.bin` into `folder` and returns a glTF file using it: a
/// 1×1 square `Rock` with two collision pieces. `Rock_COL` is a triangle
/// moved 5 along Z and doubled in X and Y, holding a hidden `Inner` of its
/// own; `Rock_col2` is the square again. Neither is drawn.
pub(super) fn rock_with_pieces(folder: &Path) -> &'static str {
    std::fs::create_dir_all(folder).unwrap();
    let floats: [f32; 27] = [
        0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 1.0, 1.0, 0.0, //
        0.0, 0.0, 0.0, 1.0, 1.0, 0.0, 0.0, 1.0, 0.0, //
        0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0, 0.0,
    ];
    let bytes: Vec<u8> = floats.iter().flat_map(|f| f.to_le_bytes()).collect();
    std::fs::write(folder.join("rock.bin"), bytes).unwrap();
    r#"{
        "asset": { "version": "2.0" },
        "buffers": [ { "uri": "rock.bin", "byteLength": 108 } ],
        "bufferViews": [
            { "buffer": 0, "byteOffset": 0, "byteLength": 72 },
            { "buffer": 0, "byteOffset": 72, "byteLength": 36 }
        ],
        "accessors": [
            { "bufferView": 0, "componentType": 5126, "count": 6, "type": "VEC3",
              "min": [0, 0, 0], "max": [1, 1, 0] },
            { "bufferView": 1, "componentType": 5126, "count": 3, "type": "VEC3",
              "min": [0, 0, 0], "max": [1, 1, 0] }
        ],
        "meshes": [
            { "primitives": [ { "attributes": { "POSITION": 0 } } ] },
            { "primitives": [ { "attributes": { "POSITION": 1 } } ] }
        ],
        "nodes": [
            { "name": "Rock", "mesh": 0 },
            { "name": "Rock_COL", "mesh": 1, "translation": [0, 0, 5], "scale": [2, 2, 1],
              "children": [3] },
            { "name": "Rock_col2", "mesh": 0 },
            { "name": "Inner", "mesh": 1 }
        ],
        "scenes": [ { "nodes": [0, 1, 2] } ],
        "scene": 0
    }"#
}

/// The rock with two collision pieces from the model tests, as one
/// `.glb` file holding its own buffer.
fn rock_glb() -> Vec<u8> {
    let folder = std::env::temp_dir().join("axcenity-made-rock");
    let json = rock_with_pieces(&folder).replace(r#""uri": "rock.bin", "#, "");
    let mut json = json.into_bytes();
    let mut bin = std::fs::read(folder.join("rock.bin")).unwrap();
    while !json.len().is_multiple_of(4) {
        json.push(b' ');
    }
    while !bin.len().is_multiple_of(4) {
        bin.push(0);
    }
    let mut glb = Vec::new();
    let total = 12 + 8 + json.len() + 8 + bin.len();
    for word in [0x4654_6C67u32, 2, total as u32] {
        glb.extend(word.to_le_bytes());
    }
    glb.extend((json.len() as u32).to_le_bytes());
    glb.extend(0x4E4F_534Au32.to_le_bytes());
    glb.extend(json);
    glb.extend((bin.len() as u32).to_le_bytes());
    glb.extend(0x004E_4942u32.to_le_bytes());
    glb.extend(bin);
    glb
}

#[test]
fn a_made_model_file_with_collision_pieces_loads_as_its_objects() {
    let assets = crate::Assets::new(std::env::temp_dir());
    assets
        .insert_model_file(":runtime/test-rock.glb", rock_glb())
        .unwrap();
    for id in [":runtime/test-rock.glb", ":runtime/test-rock.glb#Rock"] {
        assert_eq!(
            assets.request_model(id).wait(),
            crate::LoadStatus::Ready,
            "{id}"
        );
    }
}

/// A rock (two triangles) with a `_PROXY` stand-in of one triangle,
/// moved off to the side, written into `folder` (glTF text returned).
pub(super) fn rock_with_proxy(folder: &Path) -> String {
    rock_with_pieces(folder).replace(
        r#""nodes": [
            { "name": "Rock", "mesh": 0 },
            { "name": "Rock_COL", "mesh": 1, "translation": [0, 0, 5], "scale": [2, 2, 1],
              "children": [3] },
            { "name": "Rock_col2", "mesh": 0 },
            { "name": "Inner", "mesh": 1 }
        ],
        "scenes": [ { "nodes": [0, 1, 2] } ],"#,
        r#""nodes": [
            { "name": "Rock", "mesh": 0 },
            { "name": "Rock_PROXY", "mesh": 1, "translation": [0, 0, 5] }
        ],
        "scenes": [ { "nodes": [0, 1] } ],"#,
    )
}

#[test]
fn a_files_proxy_objects_stand_apart_fitted_with_it() {
    let folder = std::env::temp_dir().join(format!(
        "axcenity-gltf-proxy-{}",
        axcenity_platform::process_id()
    ));
    let _ = std::fs::remove_dir_all(&folder);
    let gltf = rock_with_proxy(&folder);
    assert!(gltf.contains("Rock_PROXY"));
    let model = load_model(gltf.as_bytes(), &folder, ModelFormat::Gltf).unwrap();
    assert_eq!(model.primitives.len(), 1, "the stand-in isn't drawn");
    assert_eq!(model.size, [1.0, 1.0, 0.0], "nor does it size the model");
    assert_eq!(model.proxy.len(), 1);
    let proxy = &model.proxy[0];
    assert_eq!(proxy.positions.len(), 3);
    assert!(proxy.lods.is_empty());
    // Fitted like the triangles: the square's middle is the origin, and
    // the stand-in sits its 5 units off (unscaled along the flat axis).
    assert!(proxy.positions.iter().all(|p| (p[2] - 5.0).abs() < 1e-5));
    assert!(proxy.positions.iter().any(|p| (p[0] + 0.5).abs() < 1e-5));
    let _ = std::fs::remove_dir_all(folder);
}

#[test]
fn a_files_col_objects_are_its_collision_pieces_not_drawn_and_not_sizing_it() {
    let folder = std::env::temp_dir().join(format!(
        "axcenity-gltf-col-{}",
        axcenity_platform::process_id()
    ));
    let _ = std::fs::remove_dir_all(&folder);
    let gltf = rock_with_pieces(&folder);
    let model = load_model(gltf.as_bytes(), &folder, ModelFormat::Gltf).unwrap();
    assert_eq!(model.primitives.len(), 1, "pieces aren't drawn");
    assert_eq!(model.size, [1.0, 1.0, 0.0], "pieces don't size the model");
    assert_eq!(model.hull_points.len(), 4);
    assert_eq!(model.collision.len(), 2);
    // Fitted like the triangles: the square's middle is the origin.
    let mut first = model.collision[0].clone();
    first.sort_by(|a, b| a.partial_cmp(b).unwrap());
    assert_eq!(
        first,
        vec![
            // `Inner`, inside `Rock_COL`, is part of the same piece.
            [-0.5, -0.5, 5.0],
            [-0.5, -0.5, 5.0],
            [-0.5, 1.5, 5.0],
            [-0.5, 1.5, 5.0],
            [1.5, -0.5, 5.0],
            [1.5, -0.5, 5.0],
        ]
    );
    assert_eq!(model.collision[1].len(), 6);
    assert!(model.collision[1].iter().all(|p| p[2] == 0.0));

    // Picking the object by name brings its pieces with it.
    let picked = load_models(
        gltf.as_bytes(),
        &folder,
        ModelFormat::Gltf,
        &[Pick::Objects(vec!["Rock".to_owned()])],
    )
    .unwrap();
    assert_eq!(picked[0].primitives.len(), 1);
    assert_eq!(picked[0].collision.len(), 2);
    // Objects inside a picked one come only if picked too, as everywhere.
    assert_eq!(picked[0].collision[0].len(), 3);
    let _ = std::fs::remove_dir_all(&folder);
}

#[test]
fn a_gltf_materials_extras_say_how_it_moves_in_the_wind() {
    let wind = |text: &str| {
        let raw = serde_json::value::RawValue::from_string(text.to_owned()).unwrap();
        let material = super::wind_of(&Some(raw));
        (material.sway, material.flutter)
    };
    assert_eq!(
        wind(r#"{"axcenity_sway": 0.4, "axcenity_flutter": 0.2, "other": "kept out"}"#),
        (0.4, 0.2)
    );
    // Past the limits, below 0, or the wrong sort of value.
    assert_eq!(
        wind(r#"{"axcenity_sway": 9, "axcenity_flutter": 3}"#),
        (2.0, super::MAX_FLUTTER)
    );
    assert_eq!(wind(r#"{"axcenity_sway": -1}"#), (0.0, 0.0));
    assert_eq!(wind(r#"{"axcenity_sway": "lots"}"#), (0.0, 0.0));
    let none = super::wind_of(&None);
    assert_eq!((none.sway, none.flutter), (0.0, 0.0));
    assert!(!none.hangs);

    // What hangs says so with `true` or a number above 0, and one value of
    // the wrong sort doesn't lose the others.
    let hangs = |extras: &str| {
        let raw = serde_json::value::RawValue::from_string(extras.to_owned()).unwrap();
        let material = super::wind_of(&Some(raw));
        (material.hangs, material.sway)
    };
    assert_eq!(
        hangs(r#"{"axcenity_sway": 0.5, "axcenity_hang": 1}"#),
        (true, 0.5)
    );
    assert_eq!(
        hangs(r#"{"axcenity_sway": 0.5, "axcenity_hang": true}"#),
        (true, 0.5)
    );
    assert_eq!(
        hangs(r#"{"axcenity_sway": 0.5, "axcenity_hang": 0}"#),
        (false, 0.5)
    );
    assert_eq!(
        hangs(r#"{"axcenity_sway": 0.5, "axcenity_hang": "yes"}"#),
        (false, 0.5)
    );
    assert_eq!(hangs(r#"{"axcenity_sway": 0.5}"#), (false, 0.5));

    // Its vertex colours are a plant's packed data only when it says so.
    let foliage = |extras: &str| {
        let raw = serde_json::value::RawValue::from_string(extras.to_owned()).unwrap();
        super::wind_of(&Some(raw)).foliage_data
    };
    assert!(foliage(
        r#"{"axcenity_sway": 0.2, "axcenity_foliage": true}"#
    ));
    assert!(!foliage(r#"{"axcenity_sway": 0.2}"#));
    assert!(!foliage(r#"{"axcenity_foliage": "yes"}"#));
    assert!(!none.foliage_data);

    // So are a road's marks of where water gathers, never with a plant's.
    let lowness = |extras: &str| {
        let raw = serde_json::value::RawValue::from_string(extras.to_owned()).unwrap();
        super::wind_of(&Some(raw)).lowness_data
    };
    assert!(lowness(r#"{"axcenity_lowness": true}"#));
    assert!(!lowness(r#"{"axcenity_lowness": false}"#));
    assert!(!lowness(
        r#"{"axcenity_lowness": true, "axcenity_foliage": true}"#
    ));
    assert!(!none.lowness_data);

    // A glossy leaf says so the same way.
    let glossy = |extras: &str| {
        let raw = serde_json::value::RawValue::from_string(extras.to_owned()).unwrap();
        let material = super::wind_of(&Some(raw));
        (material.glossy_leaf, material.flutter)
    };
    assert_eq!(
        glossy(r#"{"axcenity_flutter": 0.05, "axcenity_glossy_leaf": true}"#),
        (true, 0.05)
    );
    assert_eq!(
        glossy(r#"{"axcenity_flutter": 0.05, "axcenity_glossy_leaf": 1}"#),
        (true, 0.05)
    );
    assert_eq!(glossy(r#"{"axcenity_flutter": 0.05}"#), (false, 0.05));
    assert!(!super::wind_of(&None).glossy_leaf);
}

#[test]
fn the_same_embedded_texture_in_two_models_is_one_image() {
    let bytes = checker_png();
    let project = Path::new("project");
    let shared = embedded_key(Some(project), &bytes);
    let image = share_embedded(shared, Arc::new(Image::new(2, 2, vec![255; 16])));
    let found = shared_embedded(shared).expect("still in use");
    assert!(Arc::ptr_eq(&found, &image));
    // A second model that decoded the same bytes at the same time gets the
    // first one's image, so only one is uploaded.
    let second = share_embedded(shared, Arc::new(Image::new(2, 2, vec![255; 16])));
    assert!(Arc::ptr_eq(&second, &image));
    assert!(shared_embedded(embedded_key(Some(project), b"other bytes")).is_none());
    // Not with another project: a cooked image reads its own project's files.
    let elsewhere = embedded_key(Some(Path::new("other project")), &bytes);
    assert!(shared_embedded(elsewhere).is_none());
    // It's let go with the last model that used it.
    drop((image, found, second));
    assert!(shared_embedded(shared).is_none());
}

/// A triangle in a `.gltf` whose color comes from the texture file `texture`
/// beside it, as kits exported as `.gltf` files name theirs.
fn triangle_naming(folder: &Path, texture: &str, mesh_name: &str) -> Model {
    let floats: [f32; 24] = [
        0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0, 0.0, //
        0.0, 0.0, 1.0, 0.0, 0.0, 1.0, 0.0, 0.0, 1.0, //
        0.0, 1.0, 1.0, 1.0, 0.0, 0.0,
    ];
    let bytes: Vec<u8> = floats.iter().flat_map(|f| f.to_le_bytes()).collect();
    std::fs::write(folder.join(format!("{mesh_name}.bin")), bytes).unwrap();
    let gltf = format!(
        r#"{{
        "asset": {{ "version": "2.0" }},
        "buffers": [ {{ "uri": "{mesh_name}.bin", "byteLength": 96 }} ],
        "bufferViews": [
            {{ "buffer": 0, "byteOffset": 0, "byteLength": 36 }},
            {{ "buffer": 0, "byteOffset": 36, "byteLength": 36 }},
            {{ "buffer": 0, "byteOffset": 72, "byteLength": 24 }}
        ],
        "accessors": [
            {{ "bufferView": 0, "componentType": 5126, "count": 3, "type": "VEC3",
              "min": [0, 0, 0], "max": [1, 1, 0] }},
            {{ "bufferView": 1, "componentType": 5126, "count": 3, "type": "VEC3" }},
            {{ "bufferView": 2, "componentType": 5126, "count": 3, "type": "VEC2" }}
        ],
        "images": [ {{ "uri": "{texture}" }} ],
        "textures": [ {{ "source": 0 }} ],
        "materials": [ {{ "pbrMetallicRoughness": {{ "baseColorTexture": {{ "index": 0 }} }} }} ],
        "meshes": [ {{ "name": "{mesh_name}", "primitives": [ {{
            "attributes": {{ "POSITION": 0, "NORMAL": 1, "TEXCOORD_0": 2 }},
            "material": 0
        }} ] }} ]
    }}"#
    );
    load_model(gltf.as_bytes(), folder, ModelFormat::Gltf).unwrap()
}

#[test]
fn models_naming_the_same_texture_file_share_one_image() {
    let folder = std::env::temp_dir().join("axcenity-gltf-shared-texture-file");
    let _ = std::fs::remove_dir_all(&folder);
    std::fs::create_dir_all(&folder).unwrap();
    std::fs::write(folder.join("brick.png"), checker_png()).unwrap();
    std::fs::write(folder.join("plaster.png"), checker_png()).unwrap();
    let texture = |model: &Model| {
        model.primitives[0]
            .material
            .base_color_texture
            .clone()
            .expect("textured")
    };
    // Two buildings of one kit name the same file: one image between them.
    let corner = triangle_naming(&folder, "brick.png", "corner");
    let hotel = triangle_naming(&folder, "brick.png", "hotel");
    assert!(Arc::ptr_eq(&texture(&corner), &texture(&hotel)));
    // Another file is another image, even with the same pixels.
    let shop = triangle_naming(&folder, "plaster.png", "shop");
    assert!(!Arc::ptr_eq(&texture(&corner), &texture(&shop)));
    // A file written again since is read again.
    let file = std::fs::File::options()
        .write(true)
        .open(folder.join("brick.png"))
        .unwrap();
    file.set_modified(axcenity_platform::system_now() + std::time::Duration::from_secs(60))
        .unwrap();
    drop(file);
    let repainted = triangle_naming(&folder, "brick.png", "repainted");
    assert!(!Arc::ptr_eq(&texture(&corner), &texture(&repainted)));
}

/// Writes `face.bin` into `folder` and returns a glTF file using it: two
/// meshes, `Skin` (a 2×2 square in the XY plane, facing +Z) and `Lash` (a
/// triangle above it), with blend shapes named as Blender writes them
/// (`extras.targetNames`). `Blink_Left` lifts the square's corner 2 by 1
/// along Z and moves the lash down 1 along Y; `Smile` moves the square's
/// corner 1 right by 1 and turns its normal, and rests at 0.25.
pub(super) fn blinking_face(folder: &Path) -> &'static str {
    let _ = std::fs::remove_dir_all(folder);
    std::fs::create_dir_all(folder).unwrap();
    #[rustfmt::skip]
    let floats: Vec<f32> = vec![
        // 0: square positions (4).
        -1.0, -1.0, 0.0,  1.0, -1.0, 0.0,  1.0, 1.0, 0.0,  -1.0, 1.0, 0.0,
        // 48: square normals.
        0.0, 0.0, 1.0,  0.0, 0.0, 1.0,  0.0, 0.0, 1.0,  0.0, 0.0, 1.0,
        // 96: square Blink_Left moves.
        0.0, 0.0, 0.0,  0.0, 0.0, 0.0,  0.0, 0.0, 1.0,  0.0, 0.0, 0.0,
        // 144: square Smile moves.
        0.0, 0.0, 0.0,  1.0, 0.0, 0.0,  0.0, 0.0, 0.0,  0.0, 0.0, 0.0,
        // 192: square Smile normal changes.
        0.0, 0.0, 0.0,  0.6, 0.0, -0.2,  0.0, 0.0, 0.0,  0.0, 0.0, 0.0,
        // 240: lash positions (3).
        -1.0, 1.5, 0.0,  1.0, 1.5, 0.0,  0.0, 2.0, 0.0,
        // 276: lash Blink_Left moves.
        0.0, -1.0, 0.0,  0.0, -1.0, 0.0,  0.0, -1.0, 0.0,
    ];
    let indices: [u16; 6] = [0, 1, 2, 0, 2, 3];
    let mut bytes: Vec<u8> = floats.iter().flat_map(|f| f.to_le_bytes()).collect();
    bytes.extend(indices.iter().flat_map(|i| i.to_le_bytes()));
    std::fs::write(folder.join("face.bin"), &bytes).unwrap();
    r#"{
        "asset": { "version": "2.0" },
        "buffers": [ { "uri": "face.bin", "byteLength": 324 } ],
        "bufferViews": [
            { "buffer": 0, "byteOffset": 0, "byteLength": 48 },
            { "buffer": 0, "byteOffset": 48, "byteLength": 48 },
            { "buffer": 0, "byteOffset": 96, "byteLength": 48 },
            { "buffer": 0, "byteOffset": 144, "byteLength": 48 },
            { "buffer": 0, "byteOffset": 192, "byteLength": 48 },
            { "buffer": 0, "byteOffset": 240, "byteLength": 36 },
            { "buffer": 0, "byteOffset": 276, "byteLength": 36 },
            { "buffer": 0, "byteOffset": 312, "byteLength": 12 }
        ],
        "accessors": [
            { "bufferView": 0, "componentType": 5126, "count": 4, "type": "VEC3",
              "min": [-1, -1, 0], "max": [1, 1, 0] },
            { "bufferView": 1, "componentType": 5126, "count": 4, "type": "VEC3" },
            { "bufferView": 2, "componentType": 5126, "count": 4, "type": "VEC3",
              "min": [0, 0, 0], "max": [0, 0, 1] },
            { "bufferView": 3, "componentType": 5126, "count": 4, "type": "VEC3",
              "min": [0, 0, 0], "max": [1, 0, 0] },
            { "bufferView": 4, "componentType": 5126, "count": 4, "type": "VEC3" },
            { "bufferView": 5, "componentType": 5126, "count": 3, "type": "VEC3",
              "min": [-1, 1.5, 0], "max": [1, 2, 0] },
            { "bufferView": 6, "componentType": 5126, "count": 3, "type": "VEC3",
              "min": [0, -1, 0], "max": [0, -1, 0] },
            { "bufferView": 7, "componentType": 5123, "count": 6, "type": "SCALAR" }
        ],
        "meshes": [
            { "name": "Skin",
              "primitives": [ {
                "attributes": { "POSITION": 0, "NORMAL": 1 },
                "indices": 7,
                "targets": [ { "POSITION": 2 }, { "POSITION": 3, "NORMAL": 4 } ]
              } ],
              "weights": [0, 0.25],
              "extras": { "targetNames": ["Blink_Left", "Smile"] } },
            { "name": "Lash",
              "primitives": [ {
                "attributes": { "POSITION": 5 },
                "targets": [ { "POSITION": 6 } ]
              } ],
              "extras": { "targetNames": ["Blink_Left"] } }
        ],
        "nodes": [ { "name": "Skin", "mesh": 0 }, { "name": "Lash", "mesh": 1 } ],
        "scenes": [ { "nodes": [0, 1] } ],
        "scene": 0
    }"#
}

#[test]
fn a_gltf_files_blend_shapes_are_read_and_shared_by_name() {
    let folder = std::env::temp_dir().join(format!(
        "axcenity-gltf-face-{}",
        axcenity_platform::process_id()
    ));
    let gltf = blinking_face(&folder);
    let model = load_model(gltf.as_bytes(), &folder, ModelFormat::Gltf).unwrap();
    let names: Vec<&str> = model
        .morph_targets
        .iter()
        .map(|target| target.name.as_str())
        .collect();
    assert_eq!(
        names,
        ["Blink_Left", "Smile"],
        "one Blink_Left for both meshes"
    );
    assert_eq!(model.morph_targets[1].default_weight, 0.25);
    // The model is 2 wide and 3 tall (the lash reaches y = 2), flat in Z.
    assert_eq!(model.size, [2.0, 3.0, 0.0]);
    let skin = &model.primitives[0];
    let lash = &model.primitives[1];
    assert_eq!(skin.morphs.len(), 2);
    let blink = &skin.morphs[0];
    assert_eq!(blink.target, 0);
    assert_eq!(blink.corners, vec![2]);
    // Z is flat, so it isn't scaled: the lift stays 1.
    assert_eq!(blink.positions, vec![[0.0, 0.0, 1.0]]);
    let smile = &skin.morphs[1];
    assert_eq!(smile.corners, vec![1]);
    // X is fitted from 2 wide to 1, so the move halves.
    assert_eq!(smile.positions, vec![[0.5, 0.0, 0.0]]);
    assert!(
        Vec3::from(smile.normals[0]).length() > 0.1,
        "the file's normal change is kept"
    );
    assert_eq!(lash.morphs.len(), 1);
    assert_eq!(lash.morphs[0].target, 0);
    assert_eq!(lash.morphs[0].corners, vec![0, 1, 2]);
    // Y is fitted from 3 tall to 1.
    let down = lash.morphs[0].positions[0][1];
    assert!((down + 1.0 / 3.0).abs() < 1e-6, "{down}");

    // Leaning toward Blink_Left moves both meshes, before skinning.
    let mut posed = model.rest_posed();
    assert_eq!(posed.morph_weights(), [0.0, 0.25]);
    posed.set_morph_weights(&[1.0, 0.0]);
    let lifted = posed.primitive(&model, 0, 0);
    assert_eq!(lifted.positions[2][2], skin.positions[2][2] + 1.0);
    assert_eq!(lifted.positions[1], skin.positions[1], "Smile is off");
    let lowered = posed.primitive(&model, 1, 0);
    assert!((lowered.positions[0][1] - (lash.positions[0][1] + down)).abs() < 1e-6);
    let _ = std::fs::remove_dir_all(&folder);
}

#[test]
fn a_blend_shape_accessor_without_data_reads_as_no_moves() {
    // Blender writes a shape that doesn't move a primitive as an accessor
    // with no buffer view and no sparse values: all zeros, by the spec.
    let folder = std::env::temp_dir().join(format!(
        "axcenity-gltf-empty-shape-{}",
        axcenity_platform::process_id()
    ));
    let gltf = blinking_face(&folder).replace(
        r#"{ "bufferView": 6, "componentType": 5126, "count": 3, "type": "VEC3",
              "min": [0, -1, 0], "max": [0, -1, 0] }"#,
        r#"{ "componentType": 5126, "count": 3, "type": "VEC3",
              "min": [0, 0, 0], "max": [0, 0, 0] }"#,
    );
    assert!(
        !gltf.contains(r#""bufferView": 6"#),
        "the lash's moves are gone"
    );
    let model = load_model(gltf.as_bytes(), &folder, ModelFormat::Gltf).unwrap();
    let names: Vec<&str> = model
        .morph_targets
        .iter()
        .map(|target| target.name.as_str())
        .collect();
    assert_eq!(names, ["Blink_Left", "Smile"]);
    assert_eq!(model.primitives.len(), 2);
    let lash = model
        .primitives
        .iter()
        .find(|primitive| primitive.positions.len() == 3)
        .unwrap();
    assert!(lash.morphs.is_empty(), "the lash doesn't move");
    // Every other check still holds.
    let broken = gltf.replace(r#""bufferView": 7,"#, r#""bufferView": 99,"#);
    assert_ne!(broken, gltf);
    assert!(load_model(broken.as_bytes(), &folder, ModelFormat::Gltf).is_err());
    let _ = std::fs::remove_dir_all(&folder);
}

/// A shape stored as normalized 16-bit numbers (KHR_mesh_quantization,
/// as `pack_shapes.py` stores new hair and eyewear) moves as the same
/// shape in floats does, to within a step (1/32767 m).
#[test]
fn a_blend_shape_stored_in_16_bits_reads_as_its_floats() {
    let folder = std::env::temp_dir().join(format!(
        "axcenity-gltf-small-shape-{}",
        axcenity_platform::process_id()
    ));
    let gltf = blinking_face(&folder)
        .replace(r#""byteLength": 324 }"#, r#""byteLength": 344 }"#)
        .replace(
            r#"{ "buffer": 0, "byteOffset": 312, "byteLength": 12 }"#,
            r#"{ "buffer": 0, "byteOffset": 312, "byteLength": 12 },
            { "buffer": 0, "byteOffset": 324, "byteLength": 18 }"#,
        )
        .replace(
            r#"{ "bufferView": 6, "componentType": 5126, "count": 3, "type": "VEC3",
              "min": [0, -1, 0], "max": [0, -1, 0] }"#,
            r#"{ "bufferView": 8, "componentType": 5122, "normalized": true, "count": 3, "type": "VEC3",
              "min": [0, -32767, 0], "max": [0, -32767, 0] }"#,
        )
        .replace(r#""asset": { "version": "2.0" },"#, r#""asset": { "version": "2.0" },
        "extensionsUsed": ["KHR_mesh_quantization"],
        "extensionsRequired": ["KHR_mesh_quantization"],"#);
    assert!(gltf.contains(r#""componentType": 5122"#));
    let mut bytes = std::fs::read(folder.join("face.bin")).unwrap();
    for _ in 0..3 {
        for value in [0i16, -32767, 0] {
            bytes.extend(value.to_le_bytes());
        }
    }
    bytes.extend([0u8; 2]);
    std::fs::write(folder.join("face.bin"), &bytes).unwrap();
    let model = load_model(gltf.as_bytes(), &folder, ModelFormat::Gltf).unwrap();
    let lash = model
        .primitives
        .iter()
        .find(|primitive| primitive.positions.len() == 3)
        .unwrap();
    assert_eq!(lash.morphs.len(), 1);
    assert_eq!(lash.morphs[0].corners, vec![0, 1, 2]);
    // Y is fitted from 3 tall to 1, as the float shape's.
    let down = lash.morphs[0].positions[0][1];
    assert!((down + 1.0 / 3.0).abs() < 1e-5, "{down}");
    let _ = std::fs::remove_dir_all(&folder);
}

/// A second set of texture coordinates that isn't a region map (a
/// lightmap's) gives no regions; one that is gives each corner's index.
#[test]
fn only_a_region_map_in_the_second_coordinates_gives_regions() {
    let cell = |index: f32| [(index + 0.5) / 16.0, 0.5];
    assert_eq!(
        region_map([cell(0.0), cell(3.0), cell(14.0)].into_iter(), 3),
        vec![0, 3, 14]
    );
    assert!(region_map([[0.13, 0.71], cell(3.0)].into_iter(), 2).is_empty());
    assert!(region_map([cell(1.0), [0.1, 0.5]].into_iter(), 2).is_empty());
    assert!(region_map([cell(1.0)].into_iter(), 2).is_empty(), "too few");
}

/// Hair and cloth (CO7): a glTF material's `extras` mark it, and a hair
/// card atlas names its data and flow maps there.
#[test]
fn a_gltf_materials_extras_mark_it_hair_or_cloth_and_name_a_hair_atlas_s_maps() {
    let raw = |text: &str| Some(serde_json::value::RawValue::from_string(text.to_owned()).unwrap());
    assert_eq!(
        super::shading_of(&raw(r#"{"axcenity_shading": "hair"}"#)),
        (ModelShading::Hair, None)
    );
    assert_eq!(
        super::shading_of(&raw(r#"{"axcenity_shading": "cloth"}"#)),
        (ModelShading::Cloth, None)
    );
    assert_eq!(
        super::hair_maps_of(&raw(
            r#"{"axcenity_shading": "hair", "axcenity_hair_data": {"index": 2},
                "axcenity_hair_flow": {"index": 5}}"#
        )),
        (Some(2), Some(5))
    );
    // Only hair has them.
    assert_eq!(
        super::hair_maps_of(&raw(r#"{"axcenity_hair_data": {"index": 2}}"#)),
        (None, None)
    );
    // A shell over the head (review fixes 2), hair only.
    assert!(super::hair_shell_of(&raw(
        r#"{"axcenity_shading": "hair", "axcenity_hair_shell": true}"#
    )));
    assert!(!super::hair_shell_of(&raw(
        r#"{"axcenity_shading": "hair", "axcenity_hair_shell": false}"#
    )));
    assert!(!super::hair_shell_of(&raw(
        r#"{"axcenity_shading": "hair"}"#
    )));
    assert!(!super::hair_shell_of(&raw(
        r#"{"axcenity_hair_shell": true}"#
    )));
    assert!(!super::hair_shell_of(&None));
}

/// The example pyramid with its one material given `extras` and
/// `extensions` (JSON objects, or empty for none).
pub(super) fn pyramid_with(extras: &str, extensions: &str) -> String {
    let mut file: serde_json::Value = serde_json::from_slice(&example_bytes()).unwrap();
    let material = &mut file["materials"][0];
    if !extras.is_empty() {
        material["extras"] = serde_json::from_str(extras).unwrap();
    }
    if !extensions.is_empty() {
        material["extensions"] = serde_json::from_str(extensions).unwrap();
        file["extensionsUsed"] =
            serde_json::json!(["KHR_materials_sheen", "KHR_materials_anisotropy"]);
    }
    file.to_string()
}

#[test]
fn a_cloths_sheen_and_anisotropy_are_read_from_khr_extensions() {
    let file = pyramid_with(
        r#"{"axcenity_shading": "cloth"}"#,
        r#"{"KHR_materials_sheen": {"sheenColorFactor": [0.5, 0.25, 1.0],
                                    "sheenRoughnessFactor": 0.3},
            "KHR_materials_anisotropy": {"anisotropyStrength": 0.6,
                                         "anisotropyRotation": 1.5}}"#,
    );
    let model = load_model(file.as_bytes(), &example_folder(), ModelFormat::Gltf).unwrap();
    let material = &model.primitives[0].material;
    assert_eq!(material.shading, ModelShading::Cloth);
    assert_eq!(
        material.sheen,
        Some(Sheen {
            colour: [0.5, 0.25, 1.0],
            roughness: 0.3
        })
    );
    assert_eq!(
        material.anisotropy,
        Some(Anisotropy {
            strength: 0.6,
            rotation: 1.5
        })
    );
    // Without them: none, as glTF has it.
    let plain = pyramid_with(r#"{"axcenity_shading": "cloth"}"#, "");
    let model = load_model(plain.as_bytes(), &example_folder(), ModelFormat::Gltf).unwrap();
    assert_eq!(model.primitives[0].material.sheen, None);
    assert_eq!(model.primitives[0].material.anisotropy, None);
    // Out of range or broken values are held or left out.
    let odd = pyramid_with(
        "",
        r#"{"KHR_materials_sheen": {"sheenColorFactor": [2.0, -1.0, 0.5]},
            "KHR_materials_anisotropy": "broken"}"#,
    );
    let model = load_model(odd.as_bytes(), &example_folder(), ModelFormat::Gltf).unwrap();
    let material = &model.primitives[0].material;
    assert_eq!(material.shading, ModelShading::Standard);
    assert_eq!(
        material.sheen,
        Some(Sheen {
            colour: [1.0, 0.0, 0.5],
            roughness: 0.0
        })
    );
    assert_eq!(material.anisotropy, None);
}

#[test]
fn a_materials_clear_coat_is_read_from_khr_materials_clearcoat() {
    let coated = pyramid_with(
        "",
        r#"{"KHR_materials_clearcoat": {"clearcoatFactor": 0.8,
                                        "clearcoatRoughnessFactor": 0.1}}"#,
    );
    let model = load_model(coated.as_bytes(), &example_folder(), ModelFormat::Gltf).unwrap();
    assert_eq!(
        model.primitives[0].material.clear_coat,
        Some(ClearCoat {
            strength: 0.8,
            roughness: 0.1
        })
    );
    // glTF's defaults: no coat at all is none; a coat's roughness is 0.
    let none = pyramid_with("", r#"{"KHR_materials_clearcoat": {}}"#);
    let model = load_model(none.as_bytes(), &example_folder(), ModelFormat::Gltf).unwrap();
    assert_eq!(model.primitives[0].material.clear_coat, None);
    let mirror = pyramid_with(
        "",
        r#"{"KHR_materials_clearcoat": {"clearcoatFactor": 2.0}}"#,
    );
    let model = load_model(mirror.as_bytes(), &example_folder(), ModelFormat::Gltf).unwrap();
    assert_eq!(
        model.primitives[0].material.clear_coat,
        Some(ClearCoat {
            strength: 1.0,
            roughness: 0.0
        })
    );
    let plain = pyramid_with("", "");
    let model = load_model(plain.as_bytes(), &example_folder(), ModelFormat::Gltf).unwrap();
    assert_eq!(model.primitives[0].material.clear_coat, None);
}

#[test]
fn a_hair_cards_data_and_flow_maps_are_read_where_its_colour_map_is() {
    // The pyramid's one texture stands in for both maps.
    let file = pyramid_with(
        r#"{"axcenity_shading": "hair", "axcenity_hair_data": {"index": 0},
            "axcenity_hair_flow": {"index": 0}}"#,
        "",
    );
    let model = load_model(file.as_bytes(), &example_folder(), ModelFormat::Gltf).unwrap();
    let material = &model.primitives[0].material;
    assert_eq!(material.shading, ModelShading::Hair);
    assert!(material.hair_data_texture.is_some());
    assert!(material.hair_flow_texture.is_some());
    assert!(!material.hair_shell, "loose cards unless marked");
    assert!(model.primitives[0].images().count() >= 3);
    // Marked a shell over the head.
    let shell = pyramid_with(
        r#"{"axcenity_shading": "hair", "axcenity_hair_shell": true}"#,
        "",
    );
    let model = load_model(shell.as_bytes(), &example_folder(), ModelFormat::Gltf).unwrap();
    assert!(model.primitives[0].material.hair_shell);
    // A texture index the file hasn't: no map.
    let missing = pyramid_with(
        r#"{"axcenity_shading": "hair", "axcenity_hair_data": {"index": 9}}"#,
        "",
    );
    let model = load_model(missing.as_bytes(), &example_folder(), ModelFormat::Gltf).unwrap();
    assert!(model.primitives[0].material.hair_data_texture.is_none());
}

/// The default character's own underwear and teeth keep no simpler copies
/// (they'd cut into the skin), and its body has none, having blend shapes
/// (Paul, 2026-12-23: holes in the underwear from far away, in VR).
#[test]
fn the_default_characters_parts_have_no_simpler_copies() {
    let project = Path::new(env!("CARGO_MANIFEST_DIR")).join("../samples/projects/character");
    let assets = crate::Assets::new(project);
    let model = assets
        .model_blocking("assets/models/Humanoid/Humanoid.glb")
        .unwrap();
    for primitive in &model.primitives {
        if !primitive.joints.is_empty() {
            assert!(
                primitive.lods.is_empty(),
                "{} has {} simpler copies",
                primitive.material.name,
                primitive.lods.len()
            );
        }
    }
}

/// A 4×4 PNG of a plant's ORT map: the left half leaf (red 255, its
/// translucency 102 in blue), the right half empty (blue 255, which isn't
/// leaf so doesn't count); roughness 200 in green all over.
fn plant_ort_png() -> Vec<u8> {
    let image = image::RgbaImage::from_fn(4, 4, |x, _| match x < 2 {
        true => image::Rgba([255, 200, 102, 255]),
        false => image::Rgba([0, 200, 255, 255]),
    });
    let mut png = std::io::Cursor::new(Vec::new());
    image.write_to(&mut png, image::ImageFormat::Png).unwrap();
    png.into_inner()
}

#[test]
fn a_scanned_plants_ort_map_is_opacity_roughness_and_translucency_and_its_billboard_is_left_out() {
    let folder = std::env::temp_dir().join("axcenity-gltf-scanned-plant");
    let _ = std::fs::remove_dir_all(&folder);
    std::fs::create_dir_all(folder.join("Textures")).unwrap();
    // A square (two triangles) and one triangle, each with coordinates.
    let floats: [f32; 39] = [
        0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 1.0, 1.0, 0.0, //
        0.0, 0.0, 0.0, 1.0, 1.0, 0.0, 0.0, 1.0, 0.0, //
        0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0, 0.0, //
        0.0, 0.0, 1.0, 0.0, 1.0, 1.0, //
        0.0, 0.0, 1.0, 0.0, 0.0, 1.0,
    ];
    let floats = &floats[..];
    let mut bytes: Vec<u8> = floats.iter().flat_map(|f| f.to_le_bytes()).collect();
    // The square's six corners' coordinates: the first three again.
    bytes.extend_from_within(108..132);
    std::fs::write(folder.join("plant.bin"), &bytes).unwrap();
    std::fs::write(folder.join("Textures/T_Plant_4K_B.png"), checker_png()).unwrap();
    std::fs::write(folder.join("Textures/T_Plant_4K_ORT.png"), plant_ort_png()).unwrap();
    // As a Megascans plant's glTF for Unreal: the ORT map linked as glTF's
    // occlusion and metallic-roughness, metal, and blending.
    let gltf = r#"{
        "asset": { "version": "2.0" },
        "buffers": [ { "uri": "plant.bin", "byteLength": 180 } ],
        "bufferViews": [
            { "buffer": 0, "byteOffset": 0, "byteLength": 72 },
            { "buffer": 0, "byteOffset": 72, "byteLength": 36 },
            { "buffer": 0, "byteOffset": 108, "byteLength": 24 },
            { "buffer": 0, "byteOffset": 132, "byteLength": 48 }
        ],
        "accessors": [
            { "bufferView": 0, "componentType": 5126, "count": 6, "type": "VEC3",
              "min": [0, 0, 0], "max": [1, 1, 0] },
            { "bufferView": 1, "componentType": 5126, "count": 3, "type": "VEC3",
              "min": [0, 0, 0], "max": [1, 1, 0] },
            { "bufferView": 2, "componentType": 5126, "count": 3, "type": "VEC2" },
            { "bufferView": 3, "componentType": 5126, "count": 6, "type": "VEC2" }
        ],
        "images": [
            { "uri": "Textures/T_Plant_4K_B.png" },
            { "uri": "Textures/T_Plant_4K_ORT.png" }
        ],
        "textures": [ { "source": 0 }, { "source": 1 } ],
        "materials": [
            {
                "name": "MI_Plant",
                "alphaMode": "BLEND",
                "doubleSided": true,
                "pbrMetallicRoughness": {
                    "baseColorTexture": { "index": 0 },
                    "metallicRoughnessTexture": { "index": 1 },
                    "metallicFactor": 1.0
                },
                "occlusionTexture": { "index": 1 }
            },
            { "name": "MI_Plant_Billboard", "alphaMode": "MASK" }
        ],
        "meshes": [
            { "primitives": [ { "attributes": { "POSITION": 0, "TEXCOORD_0": 3 },
                "material": 0 } ] },
            { "primitives": [ { "attributes": { "POSITION": 1, "TEXCOORD_0": 2 },
                "material": 0 } ] },
            { "primitives": [ { "attributes": { "POSITION": 1, "TEXCOORD_0": 2 },
                "material": 1 } ] }
        ],
        "nodes": [
            { "name": "SM_Plant_VarA", "mesh": 0 },
            { "name": "SM_Plant_VarA_LOD1", "mesh": 1 },
            { "name": "SM_Plant_VarA_LOD3", "mesh": 2 },
            { "name": "SM_Plant_VarB", "mesh": 1 },
            { "name": "SM_Plant_VarB_LOD1", "mesh": 1 }
        ],
        "scenes": [ { "nodes": [0, 1, 2, 3, 4] } ],
        "scene": 0
    }"#;
    let model = load_model(gltf.as_bytes(), &folder, ModelFormat::Gltf).unwrap();
    // Two variations, with one material.
    assert_eq!(model.primitives.len(), 2);
    let plant = &model.primitives[0];
    let material = &plant.material;
    let file = |map: &Option<ChannelTexture>| {
        map.as_ref()
            .map(|map| (map.image.file.clone().unwrap(), map.channel))
    };
    let ort = "Textures/T_Plant_4K_ORT.png".to_owned();
    assert_eq!(
        file(&material.opacity_texture),
        Some((ort.clone(), Channel::Red))
    );
    assert_eq!(
        file(&material.roughness_texture),
        Some((ort, Channel::Green))
    );
    assert!(material.occlusion_texture.is_none(), "its red is opacity");
    assert!(
        material.metalness_texture.is_none(),
        "its blue is translucency"
    );
    assert_eq!(material.metalness, 0.0);
    assert!(
        (material.translucency - 0.4).abs() < 0.01,
        "{}",
        material.translucency
    );
    assert_eq!(material.alpha_mode, AlphaMode::Mask { cutoff: 0.5 });
    // Its LOD1 is its copy; the billboard isn't, nor is the other
    // variation's LOD1, though it has the same material.
    assert_eq!(plant.lods.len(), 1, "{:?}", plant.lods.len());
    assert_eq!(plant.lods[0].material.name, "MI_Plant");
    let triangles = |primitive: &Primitive| primitive.indices.len() / 3;
    assert_eq!(triangles(&plant.lods[0]), 1);
    let other = &model.primitives[1];
    assert_eq!(other.lods.iter().map(triangles).collect::<Vec<_>>(), [1]);
}

/// A model made while the game runs (a floor plan's trim, a sketch's
/// solid) gets simpler copies to draw far away only when asked for them,
/// and never clusters.
#[test]
fn a_model_made_at_runtime_gets_simpler_copies_when_asked() {
    // A bumpy sheet of 40 × 40 squares: 3,200 triangles.
    let side = 40u32;
    let mut positions = Vec::new();
    let mut uvs = Vec::new();
    for y in 0..=side {
        for x in 0..=side {
            let (u, v) = (x as f32 / side as f32, y as f32 / side as f32);
            let bump = 0.05 * (u * 6.0).sin() * (v * 5.0).cos();
            positions.push([u, v, bump]);
            uvs.push([u, v]);
        }
    }
    let normals = vec![[0.0, 0.0, 1.0]; positions.len()];
    let mut indices = Vec::new();
    for y in 0..side {
        for x in 0..side {
            let a = y * (side + 1) + x;
            let below = a + side + 1;
            indices.extend([a, a + 1, below + 1, a, below + 1, below]);
        }
    }
    let sheet = || {
        Primitive::new(
            positions.clone(),
            normals.clone(),
            uvs.clone(),
            indices.clone(),
            ModelMaterial::default(),
        )
    };
    let plain = Model::from_primitives(vec![sheet()]).unwrap();
    assert!(plain.primitives[0].lods.is_empty());
    let copied = Model::from_primitives_with_copies(vec![sheet()], Vec::new()).unwrap();
    let primitive = &copied.primitives[0];
    assert!(!primitive.lods.is_empty(), "simplified copies");
    assert!(primitive.lods[0].indices.len() < primitive.indices.len());
    assert!(primitive.clusters.is_none());
    // Too big to simplify each time it's made: none.
    let big = RUNTIME_COPIES_MOST / 3200 + 1;
    let many: Vec<Primitive> = (0..big).map(|_| sheet()).collect();
    let copied = Model::from_primitives_with_copies(many, Vec::new()).unwrap();
    assert!(copied.primitives.iter().all(|p| p.lods.is_empty()));
}

#[test]
fn a_mouths_shade_is_read_from_extras_and_fitted_from_its_front() {
    let file = pyramid_with(
        r#"{"axcenity_mouth_shade": {"darkest": 0.2, "from": 0.4, "to": 1.2}}"#,
        "",
    );
    let model = load_model(file.as_bytes(), &example_folder(), ModelFormat::Gltf).unwrap();
    let shade = model.primitives[0]
        .material
        .mouth_shade
        .expect("a mouth shade");
    assert_eq!(shade.darkest, 0.2);
    // Its front is its frontmost fitted corner, its distances in the
    // fitted model's units.
    let front = model.primitives[0]
        .positions
        .iter()
        .map(|p| p[2])
        .fold(f32::MIN, f32::max);
    assert_eq!(shade.front, front);
    assert!((shade.from - 0.4 / model.size[2]).abs() < 1e-6);
    assert!((shade.to - 1.2 / model.size[2]).abs() < 1e-6);
    // Broken or missing values: none.
    let of = |text: &str| {
        let raw = serde_json::value::RawValue::from_string(text.to_owned()).unwrap();
        super::mouth_shade_of(&Some(raw))
    };
    assert_eq!(of(r#"{"axcenity_mouth_shade": 0.2}"#), None);
    assert_eq!(
        of(r#"{"axcenity_mouth_shade": {"darkest": 0.2, "from": 0.3, "to": 0.1}}"#),
        None
    );
    assert_eq!(of(r#"{"axcenity_sway": 0.1}"#), None);
    assert_eq!(super::mouth_shade_of(&None), None);
    let clamped = of(r#"{"axcenity_mouth_shade": {"darkest": 3, "from": 0, "to": 0.1}}"#);
    assert_eq!(clamped.map(|shade| shade.darkest), Some(1.0));
}

#[test]
fn a_faces_wrinkles_are_read_from_extras_and_follow_its_shapes() {
    let extras = r#"{"axcenity_shading": "skin", "axcenity_wrinkles": {"index": 0, "slope": 1.25,
        "regions": [[{"gain": 0.5, "of": [["Smile", 1]]}, {"gain": 1.4, "of": [["Smile", 1], ["Jaw", 1]]}],
                    [{"gain": 1, "of": [["Lower", 2]]}]]}}"#;
    let file = pyramid_with(extras, "");
    let model = load_model(file.as_bytes(), &example_folder(), ModelFormat::Gltf).unwrap();
    let material = &model.primitives[0].material;
    let wrinkles = material.wrinkles.as_ref().expect("wrinkles");
    assert_eq!(wrinkles.slope, 1.25);
    assert_eq!(wrinkles.regions.len(), 2);
    // Placed like the base colour map: the same image.
    assert!(Arc::ptr_eq(
        &wrinkles.map,
        material.base_color_texture.as_ref().unwrap()
    ));
    assert!(
        model.primitives[0]
            .images()
            .any(|image| Arc::ptr_eq(image, &wrinkles.map))
    );
    // Terms add up (products of powers), at most 1; unknown shapes are 0.
    let weight = |shape: &str| match shape {
        "Smile" => 0.5,
        "Jaw" => 0.5,
        "Lower" => 0.5,
        _ => 0.0,
    };
    let strengths = wrinkles.strengths(weight);
    assert!((strengths[0] - (0.25 + 0.35)).abs() < 1e-6, "{strengths:?}");
    assert!((strengths[1] - 0.25).abs() < 1e-6);
    assert_eq!(strengths[2..], [0.0; WRINKLE_REGIONS - 2]);
    assert_eq!(wrinkles.strengths(|_| 1.0)[0], 1.0);
    assert_eq!(wrinkles.strengths(|_| 0.0), [0.0; WRINKLE_REGIONS]);

    // Only on skin, and only when they make sense.
    for odd in [
        r#"{"axcenity_wrinkles": {"index": 0, "slope": 1, "regions": [[]]}}"#,
        r#"{"axcenity_shading": "skin", "axcenity_wrinkles": {"index": 0, "slope": 0, "regions": [[]]}}"#,
        r#"{"axcenity_shading": "skin", "axcenity_wrinkles": {"index": 0, "slope": 1, "regions": []}}"#,
        r#"{"axcenity_shading": "skin", "axcenity_wrinkles": {"index": 0, "slope": 1,
            "regions": [[{"gain": 1, "of": [["A", 0]]}]]}}"#,
        r#"{"axcenity_shading": "skin", "axcenity_wrinkles": {"index": 9, "slope": 1, "regions": [[]]}}"#,
        r#"{"axcenity_shading": "skin", "axcenity_wrinkles": 3}"#,
    ] {
        let file = pyramid_with(odd, "");
        let model = load_model(file.as_bytes(), &example_folder(), ModelFormat::Gltf).unwrap();
        assert!(model.primitives[0].material.wrinkles.is_none(), "{odd}");
    }
}
