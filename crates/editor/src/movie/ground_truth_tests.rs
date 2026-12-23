use super::*;
use axcenity_core::ClassName;

fn capture_of(width: u32, height: u32, labels: Vec<u32>, ids: Vec<u64>) -> Capture {
    let pixels = (width * height) as usize;
    Capture {
        width,
        height,
        depth: vec![f32::INFINITY; pixels],
        normals: vec![[0.0, 1.0, 0.0]; pixels],
        labels,
        ids,
    }
}

#[test]
fn passes_are_named_in_a_list_and_a_wrong_name_says_which() {
    assert_eq!(
        Passes::parse("depth, ids").unwrap(),
        Passes {
            depth: true,
            ids: true,
            ..Passes::default()
        }
    );
    assert!(Passes::parse("depth,normals,ids,exr").unwrap().exr);
    assert!(!Passes::parse("").unwrap().any());
    assert!(
        Passes::parse("depth,colour")
            .unwrap_err()
            .contains("colour")
    );
}

#[test]
fn a_video_keeps_its_passes_in_a_folder_beside_it_and_a_sequence_in_its_own() {
    assert_eq!(
        passes_folder(Path::new("/out/walk.mp4"), false),
        PathBuf::from("/out/walk_passes")
    );
    assert_eq!(
        passes_folder(Path::new("/out/frames"), true),
        PathBuf::from("/out/frames")
    );
}

#[test]
fn the_cameras_intrinsics_put_the_point_ahead_in_the_middle_and_follow_the_field_of_view() {
    let camera = Camera {
        position: Vec3::new(0.0, 2.0, 10.0),
        look_at: Vec3::new(0.0, 2.0, 0.0),
        fov_y_degrees: 90.0,
    };
    let frame = CameraFrame::of(&camera, None, (200, 100));
    // At 90 degrees, half the height is one focal length.
    assert!((frame.fy - 50.0).abs() < 1e-9);
    assert_eq!((frame.cx, frame.cy), (100.0, 50.0));
    let (x, y, z) = frame.project(Vec3::new(0.0, 2.0, 0.0)).unwrap();
    assert!((x - 100.0).abs() < 1e-3 && (y - 50.0).abs() < 1e-3 && (z - 10.0).abs() < 1e-4);
    // Up in the world is up the picture (smaller y), right is right.
    let (x, y, _) = frame.project(Vec3::new(1.0, 3.0, 0.0)).unwrap();
    assert!(x > 100.0 && y < 50.0, "{x} {y}");
    assert!(frame.project(Vec3::new(0.0, 2.0, 20.0)).is_none(), "behind");
}

#[test]
fn each_item_seen_has_its_pixels_box_and_instance() {
    let mut world = World::new();
    let part = world.create(ClassName::Part).unwrap();
    world.set_parent(part, Some(world.workspace())).unwrap();
    world.set_name(part, "Crate").unwrap();
    // A 4x3 frame: label 1 (the part) in two pixels, label 2 (no instance) in one.
    let labels = vec![0, 1, 0, 0, 0, 0, 1, 2, 0, 0, 0, 0];
    let capture = capture_of(4, 3, labels, vec![axcenity_scene::item_id(part), 999]);
    let found = seen(&capture, &world);
    assert_eq!(found.len(), 2);
    assert_eq!(found[0].instance, Some(part));
    assert_eq!(found[0].pixels, 2);
    assert_eq!(found[0].box_2d, [1, 0, 2, 1]);
    assert_eq!(found[1].instance, None);

    let camera = Camera {
        position: Vec3::new(0.0, 0.0, 10.0),
        look_at: Vec3::ZERO,
        fov_y_degrees: 60.0,
    };
    let json = frame_json(
        &world,
        &capture,
        &CameraFrame::of(&camera, None, (4, 3)),
        (0, 0.0),
    );
    assert_eq!(json["frame"], 1);
    let object = &json["objects"][0];
    assert_eq!(object["path"], world.full_name(part).unwrap().as_str());
    assert_eq!(object["class"], "Part");
    assert_eq!(object["box_3d"]["corners_px"].as_array().unwrap().len(), 8);
    assert!(json["objects"][1]["path"].is_null());
}

#[test]
fn a_frames_passes_are_written_as_sixteen_bit_pngs_or_float_exr() {
    let folder = std::env::temp_dir().join(format!("axcenity-ground-truth-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&folder);
    let world = World::new();
    let mut capture = capture_of(2, 1, vec![0, 3], vec![]);
    // 10 units ahead = 3.5 m = 3500 mm.
    capture.depth[1] = 10.0;
    let camera = CameraFrame::of(
        &Camera {
            position: Vec3::Z,
            look_at: Vec3::ZERO,
            fov_y_degrees: 60.0,
        },
        None,
        (2, 1),
    );
    let all = Passes {
        depth: true,
        normals: true,
        ids: true,
        exr: false,
    };
    write_frame(&folder, all, &world, &capture, &camera, (0, 0.0)).unwrap();
    let depth = image::open(folder.join("frame_0001_depth.png"))
        .unwrap()
        .into_luma16();
    assert_eq!(depth.get_pixel(0, 0).0[0], 0, "sky");
    assert_eq!(depth.get_pixel(1, 0).0[0], 3500);
    let ids = image::open(folder.join("frame_0001_ids.png"))
        .unwrap()
        .into_luma16();
    assert_eq!(ids.get_pixel(1, 0).0[0], 3);
    let normals = image::open(folder.join("frame_0001_normals.png"))
        .unwrap()
        .into_rgb16();
    assert_eq!(normals.get_pixel(0, 0).0[1], 65535);
    assert!(folder.join("frame_0001.json").exists());

    write_frame(
        &folder,
        Passes { exr: true, ..all },
        &world,
        &capture,
        &camera,
        (1, 0.04),
    )
    .unwrap();
    let depth = image::open(folder.join("frame_0002_depth.exr"))
        .unwrap()
        .into_rgb32f();
    assert!((depth.get_pixel(1, 0).0[0] - 3.5).abs() < 1e-5);
    let _ = std::fs::remove_dir_all(&folder);
}
