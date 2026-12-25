use std::io::Write;

use super::install::sound_name;
use std::path::PathBuf;

use axcenity_toolbox::RemoteFile;
use axcenity_toolbox::http::Fixture;
use axcenity_toolbox::openverse::OPENVERSE;
use axcenity_toolbox::polyhaven::POLYHAVEN;

use super::*;

fn zip(label: &str, resolution: &str, format: &str) -> Variant {
    Variant {
        label: label.to_owned(),
        resolution: Some(resolution.to_owned()),
        format: format.to_owned(),
        package: Package::Archive,
        files: vec![RemoteFile {
            url: format!("https://ambientcg.com/get?file=Fabric086_{resolution}-{format}.zip"),
            path: format!("Fabric086_{resolution}-{format}.zip"),
            ..RemoteFile::default()
        }],
    }
}

fn record(variants: Vec<Variant>) -> AssetRecord {
    AssetRecord {
        provider: "ambientcg".into(),
        id: "Fabric086".into(),
        name: "Fabric 086".into(),
        url: "https://ambientcg.com/a/Fabric086".into(),
        license: "CC0".into(),
        thumbnail_url: "https://example.com/Fabric086.png".into(),
        maps: vec!["base_color".into(), "normal".into(), "ao".into()],
        variants,
        ..AssetRecord::default()
    }
}

/// A folder under the temp directory, removed when dropped.
struct Temp(PathBuf);

impl Temp {
    fn new(name: &str) -> Self {
        let path = std::env::temp_dir().join(format!(
            "axcenity-get-texture-{name}-{}",
            std::process::id()
        ));
        let _ = fs::remove_dir_all(&path);
        Self(path)
    }
}

impl Drop for Temp {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn package_zip() -> Vec<u8> {
    let mut cursor = std::io::Cursor::new(Vec::new());
    {
        let mut writer = zip::ZipWriter::new(&mut cursor);
        let options = zip::write::SimpleFileOptions::default();
        for name in [
            "Fabric086_2K-JPG_Color.jpg",
            "Fabric086_2K-JPG_NormalGL.jpg",
            "Fabric086.usdc",
        ] {
            writer.start_file(name, options).unwrap();
            writer.write_all(name.as_bytes()).unwrap();
        }
        writer.finish().unwrap();
    }
    cursor.into_inner()
}

#[test]
fn a_package_is_downloaded_once_and_installed_into_each_project() {
    let temp = Temp::new("twice");
    let assets = temp.0.join("Assets");
    let variant = zip("2K JPG", "2k", "jpg");
    let record = record(vec![variant.clone()]);
    let http = Fixture::default().with(&variant.files[0].url, package_zip());
    let cancel = AtomicBool::new(false);

    let first = temp.0.join("First");
    let saved = download(
        &http, &AMBIENTCG, &assets, &first, &record, &variant, &cancel,
    )
    .unwrap();
    assert!(
        matches!(&saved, DownloadResult::Saved { text, .. } if text.starts_with("Saved Fabric 086"))
    );
    let folder = first.join("assets").join("textures").join("Fabric086");
    assert!(folder.join("Fabric086.texture.json").is_file());
    assert!(folder.join("Fabric086_2K-JPG_Color.jpg").is_file());
    assert!(!folder.join("Fabric086.usdc").exists());

    // The second project is filled from the asset directory: nothing is fetched.
    let second = temp.0.join("Second");
    download(
        &Fixture::default(),
        &AMBIENTCG,
        &assets,
        &second,
        &record,
        &variant,
        &cancel,
    )
    .unwrap();
    assert!(
        second
            .join("assets/textures/Fabric086/Fabric086.texture.json")
            .is_file()
    );

    let dir = AssetDirectory::open(&assets).unwrap();
    let db = Database::open(&dir.database_path()).unwrap();
    let stored = db.asset("ambientcg:Fabric086").unwrap().unwrap();
    assert_eq!(stored.license, "CC0");
    assert!(
        db.download("ambientcg:Fabric086", "2K JPG")
            .unwrap()
            .is_some()
    );
    let installs = db.installs(&second.display().to_string()).unwrap();
    assert_eq!(installs.len(), 1);
    assert_eq!(installs[0].path, "assets/textures/Fabric086");
}

#[test]
fn a_failed_download_leaves_the_project_alone() {
    let temp = Temp::new("failed");
    let variant = zip("2K JPG", "2k", "jpg");
    let record = record(vec![variant.clone()]);
    let project = temp.0.join("Project");
    let cancel = AtomicBool::new(false);
    let err = download(
        &Fixture::default(),
        &AMBIENTCG,
        &temp.0.join("Assets"),
        &project,
        &record,
        &variant,
        &cancel,
    )
    .err()
    .unwrap();
    assert!(err.contains("no asset with that id"), "{err}");
    assert!(!project.exists());
}

/// The whole Get path against the real ambientCG: search, choose the
/// nearest to 1K JPG, download into a temporary asset directory, unpack
/// and save the texture set. Reaches the network, so run it by hand:
/// `cargo nextest run -p axcenity-editor --run-ignored only -E 'test(toolbox_panel)'`
#[test]
#[ignore = "reaches ambientCG"]
fn get_downloads_a_real_material_into_a_project() {
    let temp = Temp::new("live");
    let client = http::Client::new(Duration::from_secs(30));
    let found = search(&client, &[&AMBIENTCG], Kind::Texture, "ground", 1, false).unwrap();
    let listing = found
        .listings
        .into_iter()
        .find(|l| !l.packages.is_empty())
        .unwrap();
    let choice = variants::choose(&listing.packages, "1k", "jpg", &["png"]).unwrap();
    let project = temp.0.join("Project");
    let cancel = AtomicBool::new(false);
    let client = http::Client::new(Duration::from_secs(600));
    let saved = download(
        &client,
        &AMBIENTCG,
        &temp.0.join("Assets"),
        &project,
        &listing.record,
        choice.variant,
        &cancel,
    );
    assert!(
        matches!(saved, Ok(DownloadResult::Saved { .. })),
        "{:?}",
        saved.err()
    );
    let folder = project
        .join("assets")
        .join("textures")
        .join(&listing.record.id);
    assert!(
        folder
            .join(format!("{}{TEXTURE_SET_SUFFIX}", listing.record.id))
            .is_file()
    );
}

#[test]
fn a_listing_keeps_only_single_zip_downloads_and_names_its_maps() {
    let mut single = zip("8K EXR", "8k", "exr");
    single.package = Package::Single;
    let listing = Listing::from_record(record(vec![zip("2K JPG", "2k", "jpg"), single]));
    assert_eq!(listing.record.id, "Fabric086");
    assert_eq!(listing.record.url, "https://ambientcg.com/a/Fabric086");
    assert_eq!(listing.maps, ["color", "normal", "occlusion"]);
    assert_eq!(listing.packages.len(), 1);
    assert!(listing.preview.is_some());
}

#[test]
fn get_offers_the_nearest_package_when_the_chosen_one_is_missing() {
    let mut dialog = ToolboxPanel::idle();
    let listing = Listing::from_record(record(vec![
        zip("1K JPG", "1k", "jpg"),
        zip("4K PNG", "4k", "png"),
    ]));
    dialog.resolution = "2K".into();
    dialog.format = "JPG".into();
    let choice = dialog.package(&listing).unwrap();
    assert_eq!(choice.variant.label, "1K JPG");
    assert_eq!(choice.notes, ["No 2K here, so 1K, the nearest."]);
    assert_eq!(
        choice.describe(),
        "Gets 1K JPG. No 2K here, so 1K, the nearest."
    );
    dialog.format = "PNG".into();
    assert_eq!(dialog.package(&listing).unwrap().variant.label, "4K PNG");
    let empty = Listing::from_record(record(Vec::new()));
    assert!(dialog.package(&empty).is_none());
}

fn poly_haven_maps() -> (AssetRecord, Variant) {
    let map = |name: &str, map: &str| RemoteFile {
        url: format!("https://dl.polyhaven.org/file/{name}"),
        path: name.to_owned(),
        size: Some(name.len() as u64),
        md5: None,
        map: Some(map.to_owned()),
    };
    let variant = Variant {
        label: "2K JPG".into(),
        resolution: Some("2k".into()),
        format: "jpg".into(),
        package: Package::Maps,
        files: vec![
            map("red_brick_03_diff_2k.jpg", "base_color"),
            map("red_brick_03_nor_dx_2k.jpg", "normal_dx"),
            map("red_brick_03_nor_gl_2k.jpg", "normal"),
            map("red_brick_03_rough_2k.jpg", "roughness"),
            map("red_brick_03_ao_2k.jpg", "ao"),
            map("red_brick_03_arm_2k.jpg", "arm"),
        ],
    };
    let record = AssetRecord {
        provider: "polyhaven".into(),
        id: "red_brick_03".into(),
        name: "Red Brick 03".into(),
        url: "https://polyhaven.com/a/red_brick_03".into(),
        license: "CC0".into(),
        ..AssetRecord::default()
    };
    (record, variant)
}

#[test]
fn a_poly_haven_result_is_looked_up_before_get() {
    let (record, _) = poly_haven_maps();
    let listing = Listing::from_record(record);
    assert!(listing.lookup);
    assert!(listing.packages.is_empty());
    let mut dialog = ToolboxPanel::idle();
    dialog.page = Some(Page {
        listings: vec![listing],
        number: 1,
        more: Vec::new(),
    });
    assert!(
        dialog
            .package(&dialog.page.as_ref().unwrap().listings[0])
            .is_none()
    );
}

#[test]
fn poly_haven_maps_install_as_a_texture_set_without_the_spare_maps() {
    let temp = Temp::new("polyhaven");
    let (record, variant) = poly_haven_maps();
    let variant = needed_maps(&variant);
    let kept: Vec<_> = variant
        .files
        .iter()
        .filter_map(|f| f.map.as_deref())
        .collect();
    assert_eq!(kept, ["base_color", "normal", "roughness", "ao"]);
    let http = variant.files.iter().fold(Fixture::default(), |http, file| {
        http.with(&file.url, file.path.as_bytes())
    });
    let project = temp.0.join("Project");
    let cancel = AtomicBool::new(false);
    let saved = download(
        &http,
        &POLYHAVEN,
        &temp.0.join("Assets"),
        &project,
        &record,
        &variant,
        &cancel,
    );
    assert!(
        matches!(saved, Ok(DownloadResult::Saved { .. })),
        "{:?}",
        saved.err()
    );
    let folder = project.join("assets").join("textures").join("red_brick_03");
    let set = axcenity_assets::read_texture_set(&folder.join("red_brick_03.texture.json")).unwrap();
    assert_eq!(set.source, "polyhaven");
    assert_eq!(set.maps.len(), 4);
    assert!(set.maps.iter().all(|map| !map.flip_green));
    assert!(!folder.join("red_brick_03_nor_dx_2k.jpg").exists());
}

/// Get against the real Poly Haven: search, look the record up, choose
/// the nearest to 1K JPG, download and save the texture set. Reaches the
/// network, so run it by hand (see the ambientCG one above).
#[test]
#[ignore = "reaches Poly Haven"]
fn get_downloads_a_real_poly_haven_texture_into_a_project() {
    let temp = Temp::new("polyhaven-live");
    let client = http::Client::new(Duration::from_secs(600));
    let listings = search(&client, &[&POLYHAVEN], Kind::Texture, "brick", 1, false)
        .unwrap()
        .listings;
    let listing = &listings[0];
    assert!(listing.lookup);
    let full = POLYHAVEN.record(&client, &listing.record.id).unwrap();
    let listing = Listing::from_record(full.clone());
    let choice = pick(&listing, "1K", "JPG").unwrap();
    let variant = needed_maps(choice.variant);
    let project = temp.0.join("Project");
    let cancel = AtomicBool::new(false);
    let saved = download(
        &client,
        &POLYHAVEN,
        &temp.0.join("Assets"),
        &project,
        &full,
        &variant,
        &cancel,
    );
    assert!(
        matches!(saved, Ok(DownloadResult::Saved { .. })),
        "{:?}",
        saved.err()
    );
    let set_file = project
        .join("assets")
        .join("textures")
        .join(&full.id)
        .join(format!("{}{TEXTURE_SET_SUFFIX}", full.id));
    assert!(set_file.is_file());
}

fn single(
    kind: Kind,
    provider: &str,
    id: &str,
    name: &str,
    url: &str,
    format: &str,
) -> (AssetRecord, Variant) {
    let variant = Variant {
        label: format!("4K {}", format.to_uppercase()),
        resolution: (kind == Kind::Hdri).then(|| "4k".to_owned()),
        format: format.to_owned(),
        package: Package::Single,
        files: vec![RemoteFile {
            url: url.to_owned(),
            path: url.rsplit('/').next().unwrap().to_owned(),
            ..RemoteFile::default()
        }],
    };
    let record = AssetRecord {
        provider: provider.into(),
        id: id.into(),
        kind,
        name: name.into(),
        license: if kind == Kind::Sound {
            "CC-BY".into()
        } else {
            "CC0".into()
        },
        authors: vec!["Jane Doe".into()],
        ..AssetRecord::default()
    };
    (record, variant)
}

#[test]
fn a_sky_lands_in_assets_sky_named_by_its_resolution() {
    let temp = Temp::new("sky");
    let url = "https://dl.polyhaven.org/fish_eagle_hill_4k.hdr";
    let (record, variant) = single(
        Kind::Hdri,
        "polyhaven",
        "fish_eagle_hill",
        "Fish Eagle Hill",
        url,
        "hdr",
    );
    let http = Fixture::default().with(url, "radiance");
    let project = temp.0.join("Project");
    let cancel = AtomicBool::new(false);
    let saved = download(
        &http,
        &POLYHAVEN,
        &temp.0.join("Assets"),
        &project,
        &record,
        &variant,
        &cancel,
    );
    assert!(
        matches!(&saved, Ok(DownloadResult::Saved { text, .. }) if text.ends_with("in assets/sky/fish_eagle_hill_4k.hdr.")),
        "{saved:?}"
    );
    assert_eq!(
        fs::read(project.join("assets/sky/fish_eagle_hill_4k.hdr")).unwrap(),
        b"radiance"
    );
}

#[test]
fn a_sound_lands_in_assets_audio_with_its_licence_named() {
    let temp = Temp::new("sound");
    let url = "https://cdn.freesound.org/previews/1/door.mp3";
    let id = "4bd0a3e8-1111-2222-3333-444455556666";
    let (record, variant) = single(Kind::Sound, "openverse", id, "Creaking Door!", url, "mp3");
    let http = Fixture::default().with(url, "mp3 bytes");
    let project = temp.0.join("Project");
    let cancel = AtomicBool::new(false);
    let saved = download(
        &http,
        &OPENVERSE,
        &temp.0.join("Assets"),
        &project,
        &record,
        &variant,
        &cancel,
    );
    assert!(
        matches!(&saved, Ok(DownloadResult::Saved { text, .. })
            if text == "Saved Creaking Door! (CC BY) in assets/audio/creaking-door-4bd0a3e8.mp3."),
        "{saved:?}"
    );
    assert!(
        project
            .join("assets/audio/creaking-door-4bd0a3e8.mp3")
            .is_file()
    );
}

#[test]
fn each_tab_offers_only_packages_it_can_install() {
    let (_, sky) = single(
        Kind::Hdri,
        "polyhaven",
        "a",
        "A",
        "https://dl.polyhaven.org/a.exr",
        "exr",
    );
    assert!(usable(Kind::Hdri, &sky));
    assert!(!usable(Kind::Texture, &sky));
    let mut zip_sky = zip("4K", "4k", "");
    zip_sky.format = String::new();
    assert!(usable(Kind::Hdri, &zip_sky));
    let (_, sound) = single(
        Kind::Sound,
        "openverse",
        "a",
        "A",
        "https://x.org/a.mp3",
        "mp3",
    );
    assert!(usable(Kind::Sound, &sound));
    let (_, odd) = single(
        Kind::Sound,
        "openverse",
        "a",
        "A",
        "https://x.org/a.aiff",
        "aiff",
    );
    assert!(!usable(Kind::Sound, &odd));
    assert!(!usable(Kind::Sound, &zip("2K JPG", "2k", "jpg")));
}

#[test]
fn sound_names_are_plain_and_unique() {
    let record = |name: &str, id: &str| AssetRecord {
        name: name.into(),
        id: id.into(),
        ..AssetRecord::default()
    };
    assert_eq!(
        sound_name(&record("Rain on a Tin Roof", "ab-cd-ef")),
        "rain-on-a-tin-roof-abcdef"
    );
    assert_eq!(sound_name(&record("???", "1234567890")), "sound-12345678");
}

/// Gets the first result of a real search on `source` into a project at
/// the smallest package, looking the record up first when it needs it.
fn get_first(
    source: &dyn AssetSource,
    kind: Kind,
    words: &str,
    resolution: &str,
    format: &str,
) -> String {
    let temp = Temp::new(&format!("live-{}", source.info().key));
    let client = http::Client::new(Duration::from_secs(600));
    let found = search(&client, &[source], kind, words, 1, false).unwrap();
    let listing = found.listings.into_iter().next().expect("a result");
    let listing = if listing.lookup {
        Listing::from_record(source.record(&client, &listing.record.id).unwrap())
    } else {
        listing
    };
    let choice = pick(&listing, resolution, format).expect("a usable package");
    let variant = needed_maps(choice.variant);
    let cancel = AtomicBool::new(false);
    let project = temp.0.join("Project");
    let saved = download(
        &client,
        source,
        &temp.0.join("Assets"),
        &project,
        &listing.record,
        &variant,
        &cancel,
    );
    match saved {
        Ok(DownloadResult::Saved { text, .. }) => text,
        other => panic!("{other:?}"),
    }
}

/// Skies and sounds from the real sources. Reaches the network, so run
/// it by hand (see the ambientCG texture one above).
#[test]
#[ignore = "reaches ambientCG, Poly Haven and Openverse"]
fn get_downloads_real_skies_and_sounds() {
    for (source, words, format) in [
        (&AMBIENTCG as &dyn AssetSource, "sky", "EXR"),
        (&POLYHAVEN, "sunset", "HDR"),
    ] {
        let text = get_first(source, Kind::Hdri, words, "1K", format);
        assert!(text.contains("in assets/sky/"), "{text}");
    }
    let text = get_first(&OPENVERSE, Kind::Sound, "door", "", "MP3");
    assert!(text.contains("in assets/audio/"), "{text}");
}

fn bundle(gltf: &str) -> (AssetRecord, Variant, Fixture) {
    let file = |path: &str, body: &str| RemoteFile {
        url: format!("https://dl.polyhaven.org/file/ph-assets/Models/{path}"),
        path: path.to_owned(),
        size: Some(body.len() as u64),
        md5: None,
        map: None,
    };
    let files = [
        ("chair_01_1k.gltf", gltf),
        ("chair_01.bin", "buffer"),
        ("textures/chair_01_diff_1k.jpg", "jpeg"),
    ];
    let variant = Variant {
        label: "1K GLTF".into(),
        resolution: Some("1k".into()),
        format: "gltf".into(),
        package: Package::Bundle,
        files: files.iter().map(|(path, body)| file(path, body)).collect(),
    };
    let http = files.iter().fold(Fixture::default(), |http, (path, body)| {
        http.with(&file(path, body).url, *body)
    });
    let record = AssetRecord {
        provider: "polyhaven".into(),
        id: "chair_01".into(),
        kind: Kind::Model,
        name: "Chair 01".into(),
        license: "CC0".into(),
        variants: vec![variant.clone()],
        ..AssetRecord::default()
    };
    (record, variant, http)
}

#[test]
fn a_poly_haven_model_is_fetched_whole_and_handed_to_the_import_dialog() {
    let temp = Temp::new("model");
    let gltf = r#"{"asset": {"version": "2.0"}, "buffers": [{"uri": "chair_01.bin"}],
                   "images": [{"uri": "textures/chair_01_diff_1k.jpg"}]}"#;
    let (record, variant, http) = bundle(gltf);
    assert!(usable(Kind::Model, &variant));
    assert!(!usable(Kind::Texture, &variant));
    let project = temp.0.join("Project");
    let saved = download(
        &http,
        &POLYHAVEN,
        &temp.0.join("Assets"),
        &project,
        &record,
        &variant,
        &AtomicBool::new(false),
    )
    .unwrap();
    let DownloadResult::Saved {
        installed: Installed::Model { file, key, variant },
        ..
    } = saved
    else {
        panic!("{saved:?}");
    };
    assert_eq!(file.file_name().unwrap(), "chair_01_1k.gltf");
    assert!(
        file.parent()
            .unwrap()
            .join("textures/chair_01_diff_1k.jpg")
            .is_file()
    );
    assert_eq!(
        (key.as_str(), variant.as_str()),
        ("polyhaven:chair_01", "1K GLTF")
    );
    // The Import dialog copies it in; nothing is in the project before.
    assert!(!project.exists());
}

#[test]
fn a_model_that_reaches_outside_its_folder_is_refused() {
    let temp = Temp::new("escape");
    let gltf = r#"{"asset": {"version": "2.0"}, "buffers": [{"uri": "../../metadata.db"}]}"#;
    let (record, variant, http) = bundle(gltf);
    let err = download(
        &http,
        &POLYHAVEN,
        &temp.0.join("Assets"),
        &temp.0.join("Project"),
        &record,
        &variant,
        &AtomicBool::new(false),
    )
    .unwrap_err();
    assert!(err.contains("outside its folder"), "{err}");
}

#[test]
fn a_texture_install_is_recorded_in_the_projects_asset_sources() {
    let temp = Temp::new("sources");
    let variant = zip("2K JPG", "2k", "jpg");
    let record = record(vec![variant.clone()]);
    let http = Fixture::default().with(&variant.files[0].url, package_zip());
    let project = temp.0.join("Project");
    download(
        &http,
        &AMBIENTCG,
        &temp.0.join("Assets"),
        &project,
        &record,
        &variant,
        &AtomicBool::new(false),
    )
    .unwrap();
    let snapshot = axcenity_toolbox::provenance::Snapshot::read(&project).unwrap();
    assert_eq!(snapshot.files.len(), 1);
    assert_eq!(snapshot.files[0].path, "assets/textures/Fabric086");
    assert!(snapshot.files[0].uid.is_some(), "the texture set has an ID");
    let source = snapshot
        .source_of("assets/textures/Fabric086/Fabric086_2K-JPG_Color.jpg")
        .unwrap();
    assert_eq!(source.name, "Fabric 086");
}

#[test]
fn make_material_names_each_map_of_the_texture_set() {
    use axcenity_assets::{Channel, MapSlot, TextureSet, TextureSetMap};
    let map = |slot, path: &str, channel, flip_green| TextureSetMap {
        slot,
        path: path.into(),
        channel,
        invert: false,
        flip_green,
    };
    let set = TextureSet {
        source: "ambientcg".into(),
        asset_id: "Rock030".into(),
        link: String::new(),
        maps: vec![
            map(
                MapSlot::BaseColor,
                "assets/textures/Rock030/c.jpg",
                Channel::Red,
                false,
            ),
            map(
                MapSlot::Normal,
                "assets/textures/Rock030/n.jpg",
                Channel::Red,
                true,
            ),
            map(
                MapSlot::Roughness,
                "assets/textures/Rock030/arm.jpg",
                Channel::Green,
                false,
            ),
        ],
    };
    let material = install::material_from_set(&set);
    let maps = &material.maps;
    assert_eq!(
        maps.color.as_ref().unwrap().path.as_deref(),
        Some("assets/textures/Rock030/c.jpg")
    );
    assert_eq!(maps.normal.as_ref().unwrap().direct_x, Some(true));
    assert_eq!(
        maps.roughness.as_ref().unwrap().channel,
        Some(Channel::Green)
    );
    assert!(maps.metalness.is_none());
    assert_eq!(material.roughness, Some(1.0));
    assert_eq!(material.metalness, None);
}

fn spot() -> Spot {
    Spot {
        point: Vector3::new(4.0, 0.0, -2.0),
        normal: Vector3::new(0.0, 1.0, 0.0),
        part: None,
        ui: None,
    }
}

#[test]
fn a_dropped_texture_set_or_sound_carries_where_it_was_let_go() {
    let mut target = Some(Target::Drop(spot()));
    let action = installed_action(
        Installed::TextureSet {
            path: "assets/textures/Rock030/Rock030.texture.json".into(),
            name: "Rock 030".into(),
        },
        &mut target,
    );
    assert_eq!(
        action,
        ToolboxAction::TextureSet {
            path: "assets/textures/Rock030/Rock030.texture.json".into(),
            name: "Rock 030".into(),
            target: Some(Target::Drop(spot())),
        }
    );
    assert_eq!(target, None, "a drop places one asset");

    let mut target = Some(Target::Drop(spot()));
    let action = installed_action(
        Installed::Sound("assets/audio/rain.ogg".into()),
        &mut target,
    );
    assert_eq!(
        action,
        ToolboxAction::Sound {
            path: "assets/audio/rain.ogg".into(),
            target: Some(Target::Drop(spot())),
        }
    );
    assert_eq!(target, None);
}

#[test]
fn a_terrain_layer_waits_for_a_texture_and_a_drop_never_outlives_its_get() {
    let layer = Target::TerrainLayer(InstanceId::from_bits(1));
    // A sound got while a layer waits leaves the layer waiting.
    let mut target = Some(layer);
    let action = installed_action(Installed::Sound("assets/audio/a.ogg".into()), &mut target);
    assert_eq!(
        action,
        ToolboxAction::Sound {
            path: "assets/audio/a.ogg".into(),
            target: None,
        }
    );
    assert_eq!(target, Some(layer));
    // A sky or a model dropped on the scene can't be placed there (the
    // sky asks, the model goes through the Import dialog): the drop is
    // used up, so the next Get isn't placed where this one was let go.
    let mut target = Some(Target::Drop(spot()));
    let action = installed_action(Installed::Sky("assets/sky/a_2k.hdr".into()), &mut target);
    assert_eq!(action, ToolboxAction::AskSky("assets/sky/a_2k.hdr".into()));
    assert_eq!(target, None);
    let mut target = Some(Target::Drop(spot()));
    installed_action(
        Installed::Model {
            file: PathBuf::from("Chair.glb"),
            key: "polyhaven:chair".into(),
            variant: "glTF 1K".into(),
        },
        &mut target,
    );
    assert_eq!(target, None);
}

/// G1: a card let go over the Assets panel hands its texture set or
/// sound back for the panel to show; a sky or model uses the drop up.
#[test]
fn a_card_dropped_on_the_assets_panel_is_shown_there() {
    let mut target = Some(Target::Assets);
    let action = installed_action(
        Installed::TextureSet {
            path: "assets/textures/rock.texture.json".into(),
            name: "Rock".into(),
        },
        &mut target,
    );
    assert_eq!(
        action,
        ToolboxAction::TextureSet {
            path: "assets/textures/rock.texture.json".into(),
            name: "Rock".into(),
            target: Some(Target::Assets),
        }
    );
    assert_eq!(target, None);
    let mut target = Some(Target::Assets);
    let action = installed_action(
        Installed::Sound("assets/sounds/bird.ogg".into()),
        &mut target,
    );
    assert_eq!(
        action,
        ToolboxAction::Sound {
            path: "assets/sounds/bird.ogg".into(),
            target: Some(Target::Assets),
        }
    );
    assert_eq!(target, None);
    let mut target = Some(Target::Assets);
    installed_action(Installed::Sky("assets/sky/a_2k.hdr".into()), &mut target);
    assert_eq!(target, None);
}

#[test]
fn a_dropped_card_that_is_gone_or_waits_on_a_download_is_refused() {
    let ctx = egui::Context::default();
    let mut panel = ToolboxPanel::idle();
    let drag = CardDrag {
        key: "ambientcg:Rock030".into(),
        name: "Rock 030".into(),
    };
    let project = Path::new("project");
    // No results shown: the card is gone.
    assert!(!panel.get_dropped(&ctx, project, &drag, Target::Drop(spot())));
    assert_eq!(panel.target, None);
    assert!(panel.error.as_deref().unwrap().contains("no longer"));
    // A download running: wait for it.
    let (_tx, rx) = mpsc::channel();
    panel.download = Some(Job { rx });
    assert!(!panel.get_dropped(&ctx, project, &drag, Target::Drop(spot())));
    assert!(panel.error.as_deref().unwrap().starts_with("Wait"));
    assert_eq!(panel.target, None);
}

/// A model got with Look in 3D opens in Quick Look, not the Import dialog,
/// and an ordinary Get of it afterwards imports it as before.
#[test]
fn a_model_got_to_look_at_opens_in_quick_look_not_the_import_dialog() {
    let ctx = egui::Context::default();
    let mut panel = ToolboxPanel::idle();
    let saved = |key: &str| {
        Ok(DownloadResult::Saved {
            text: "Got it; choose how to import it.".into(),
            installed: Installed::Model {
                file: PathBuf::from("lib/models/polyhaven/chair/1k/chair.gltf"),
                key: key.into(),
                variant: "1k".into(),
            },
        })
    };
    panel.look_after = Some("polyhaven:chair".into());
    let (tx, rx) = mpsc::channel();
    panel.download = Some(Job { rx });
    tx.send(saved("polyhaven:chair")).unwrap();
    let mut actions = Vec::new();
    panel.poll(&ctx, &mut actions);
    assert!(
        actions.iter().any(|action| matches!(
            action,
            ToolboxAction::LookAt { file, .. } if file.ends_with("chair.gltf")
        )),
        "Quick Look"
    );
    assert!(
        !actions
            .iter()
            .any(|action| matches!(action, ToolboxAction::ImportModel { .. })),
        "no Import dialog"
    );
    assert_eq!(panel.look_after, None);
    let (tx, rx) = mpsc::channel();
    panel.download = Some(Job { rx });
    tx.send(saved("polyhaven:chair")).unwrap();
    let mut actions = Vec::new();
    panel.poll(&ctx, &mut actions);
    assert!(
        actions
            .iter()
            .any(|action| matches!(action, ToolboxAction::ImportModel { .. })),
        "Get imports it"
    );
}
