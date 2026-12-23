use super::*;

fn with_volume() -> Config {
    Config {
        samples: 20,
        seed: 7,
        presets: vec!["Clear Day".into(), "Overcast".into()],
        clock_time: Some([7.0, 18.0]),
        dates: vec!["2026-03-20".into(), "2026-06-21".into()],
        volume: Some(Volume::default()),
        ..Config::default()
    }
}

#[test]
fn the_same_seed_gives_the_same_samples_and_another_seed_others() {
    let config = with_volume();
    let first = plan(&config, &[]).unwrap();
    assert_eq!(first, plan(&config, &[]).unwrap());
    assert_eq!(first.len(), 20);
    let other = plan(
        &Config {
            seed: 8,
            ..config.clone()
        },
        &[],
    )
    .unwrap();
    assert_ne!(first, other);
    // More samples don't change the ones before.
    let more = plan(
        &Config {
            samples: 30,
            ..config
        },
        &[],
    )
    .unwrap();
    assert_eq!(more[..20], first[..]);
}

#[test]
fn each_pick_stays_inside_what_the_config_allows_and_varies() {
    let config = with_volume();
    let samples = plan(&config, &[]).unwrap();
    let volume = Volume::default();
    for sample in &samples {
        let hours = sample.clock_time.unwrap();
        assert!((7.0..18.0).contains(&hours), "{hours}");
        assert!(config.presets.contains(sample.preset.as_ref().unwrap()));
        assert!(config.dates.contains(sample.date.as_ref().unwrap()));
        let View::Free(camera) = &sample.view else {
            panic!("only a volume was given");
        };
        for axis in 0..3 {
            let at = camera.position.to_array()[axis];
            assert!(at >= volume.min[axis] && at <= volume.max[axis], "{at}");
        }
        assert!((45.0..=60.0).contains(&camera.fov_y_degrees));
    }
    let presets: std::collections::BTreeSet<_> = samples.iter().map(|s| s.preset.clone()).collect();
    assert_eq!(presets.len(), 2, "both presets come up in 20 samples");
}

#[test]
fn cameras_and_a_volume_share_the_samples_and_nothing_to_look_from_is_an_error() {
    let cameras = vec!["Workspace/Front".to_owned(), "Workspace/Side".to_owned()];
    let samples = plan(&with_volume(), &cameras).unwrap();
    let through = samples
        .iter()
        .filter(|sample| matches!(sample.view, View::Camera(_)))
        .count();
    assert!(
        through > 3 && through < 17,
        "{through} of 20 through Cameras"
    );
    let only_cameras = plan(
        &Config {
            volume: None,
            ..with_volume()
        },
        &cameras,
    )
    .unwrap();
    assert!(
        only_cameras
            .iter()
            .all(|sample| matches!(&sample.view, View::Camera(path) if cameras.contains(path)))
    );
    // Left out, the world's own environment is kept.
    let plain = plan(&Config::default(), &cameras).unwrap();
    assert!(
        plain
            .iter()
            .all(|sample| sample.preset.is_none() && sample.clock_time.is_none())
    );
    assert!(
        plan(&Config::default(), &[])
            .unwrap_err()
            .contains("no cameras")
    );
}

#[test]
fn a_config_reads_with_defaults_and_a_misspelt_field_is_named() {
    let config = parse_config(r#"{ "samples": 3, "volume": { "min": [0, 1, 0] } }"#).unwrap();
    assert_eq!(config.samples, 3);
    assert_eq!(config.size, [1280, 720]);
    assert_eq!(config.volume.unwrap().min, [0.0, 1.0, 0.0]);
    let wrong = parse_config(r#"{ "sample": 3 }"#).unwrap_err();
    assert!(wrong.contains("sample"), "{wrong}");
}

#[test]
fn tagged_cameras_are_looked_through_and_the_picks_go_into_the_world() {
    let mut world = World::new();
    let workspace = world.workspace();
    let mut front = None;
    for (name, tagged) in [("Front", true), ("Side", true)] {
        let camera = world.create(ClassName::Camera).unwrap();
        front = front.or(Some(camera));
        world.set_name(camera, name).unwrap();
        world.set_parent(camera, Some(workspace)).unwrap();
        if tagged {
            world.add_tag(camera, "Synthetic").unwrap();
        }
    }
    let config = Config {
        cameras: vec!["Workspace/Side".into()],
        camera_tag: Some("Synthetic".into()),
        ..Config::default()
    };
    // Side is named and tagged: listed once.
    let front_path = binding_path(&world, front.unwrap()).unwrap();
    assert_eq!(
        camera_paths(&world, &config),
        ["Workspace/Side".to_owned(), front_path]
    );

    let sample = Sample {
        index: 0,
        preset: None,
        clock_time: Some(9.5),
        date: Some("2026-06-21".into()),
        view: View::Camera("Workspace/Front".into()),
    };
    dress(&mut world, &Assets::default(), &sample).unwrap();
    let lighting = world.get(world.lighting()).unwrap();
    assert_eq!(lighting.property("ClockTime"), Some(&Value::Number(9.5)));
    assert_eq!(
        lighting.property("Date"),
        Some(&Value::String("2026-06-21".into()))
    );
    let json = sample_json(7, &sample);
    assert_eq!(json["view"]["camera"], "Workspace/Front");
    assert_eq!(json["seed"], 7);
}

#[test]
fn a_samples_files_are_gathered_under_its_name_with_its_picks() {
    let out = std::env::temp_dir().join(format!("axcenity-synthetic-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&out);
    let scratch = out.join(".sample_0003");
    std::fs::create_dir_all(&scratch).unwrap();
    for name in [
        ".sample_0003_0001.png",
        "frame_0001_depth.png",
        "frame_0001_ids.png",
    ] {
        std::fs::write(scratch.join(name), b"x").unwrap();
    }
    std::fs::write(scratch.join("frame_0001.json"), r#"{"frame": 1}"#).unwrap();
    gather(
        &scratch,
        &out,
        "sample_0003",
        &serde_json::json!({"seed": 2}),
    )
    .unwrap();
    for name in [
        "sample_0003.png",
        "sample_0003_depth.png",
        "sample_0003_ids.png",
    ] {
        assert!(out.join(name).is_file(), "{name}");
    }
    let json: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(out.join("sample_0003.json")).unwrap())
            .unwrap();
    assert_eq!(json["frame"], 1);
    assert_eq!(json["sample"]["seed"], 2);
    assert!(!scratch.exists());
    let _ = std::fs::remove_dir_all(&out);
}

#[test]
fn a_batch_renders_each_sample_with_its_passes() {
    if super::super::cli::device(false).is_err() {
        eprintln!("skipped: no graphics adapter on this machine");
        return;
    }
    let project = Path::new(env!("CARGO_MANIFEST_DIR")).join("../samples/projects/part");
    let out = std::env::temp_dir().join(format!("axcenity-synthetic-run-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&out);
    let config = Config {
        samples: 2,
        size: [96, 64],
        quality: "Low".into(),
        warm_up: 1,
        clock_time: Some([8.0, 16.0]),
        volume: Some(Volume {
            min: [-20.0, 4.0, 15.0],
            max: [20.0, 10.0, 25.0],
            ..Volume::default()
        }),
        ..Config::default()
    };
    assert_eq!(run(&project, &config, &out).unwrap(), 2);
    for stem in ["sample_0001", "sample_0002"] {
        for pass in [".png", "_depth.png", "_normals.png", "_ids.png", ".json"] {
            assert!(out.join(format!("{stem}{pass}")).is_file(), "{stem}{pass}");
        }
    }
    let dataset: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(out.join("dataset.json")).unwrap()).unwrap();
    assert_eq!(dataset["samples"].as_array().unwrap().len(), 2);
    let _ = std::fs::remove_dir_all(&out);
}
