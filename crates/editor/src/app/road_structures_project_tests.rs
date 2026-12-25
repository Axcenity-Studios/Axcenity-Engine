//! A tool, not a test: makes a project with every kind of road structure
//! (every kind of bridge over a valley, a girder bridge between high
//! embankments at x = 0, both tunnels through a ridge, a causeway with
//! stone sides, and a box culvert and gabion sides over two streams),
//! drawn with the Roads tool as a person
//! draws them, to look at in the real renderer with the player's
//! `shoot_project` (`AXCENITY_SHOT_GENERATE=1`).
//!
//! `AXCENITY_STRUCTURES_PROJECT=<parent folder> cargo test -p axcenity-editor
//! -- --ignored make_road_structures_project` writes `Road Structures` and
//! `Road Structures Night` (the same at 22:00) there.

use axcenity_core::spline::Elevation;
use axcenity_core::{EnumItem, TerrainData, Value, Vector3};
use axcenity_procedural::PathPreset;
use axcenity_procedural::structures::{BridgeKind, TunnelKind};
use axcenity_render::glam::Vec3;
use axcenity_terrain::generate::Preset;

use super::*;

/// The terrain is 1024 units square, 200 high, its flat ground at Y = 20.
const SIZE: f32 = 1024.0;
const HEIGHT: f32 = 200.0;
const SAMPLES: usize = 513;

/// The ground's height at world (`x`, `z`): a valley 36 deep along X
/// round z = -300 with steep sides (so its bridges' abutments stand
/// tall), a ridge 45 high along X round z = 280, low wavy ground between.
fn ground(x: f32, z: f32) -> f32 {
    let smooth = |t: f32| t * t * (3.0 - 2.0 * t);
    let across = (z + 300.0).abs();
    let valley = 36.0 * (1.0 - smooth(((across - 25.0) / 22.0).clamp(0.0, 1.0)))
        + 5.0 * (1.0 - (across / 14.0).min(1.0)).powi(2);
    let ridge = 45.0 * (1.0 - smooth((((z - 280.0).abs() - 50.0) / 70.0).clamp(0.0, 1.0)));
    // Two streams along Z beside the causeway's ends, for a culvert
    // (x = 400) and gabion sides (x = -400) to cross.
    let stream = 9.0
        * (1.0 - smooth((((x.abs() - 400.0).abs() - 4.0) / 18.0).clamp(0.0, 1.0)))
        * (1.0 - smooth((((z - 110.0).abs() - 45.0) / 25.0).clamp(0.0, 1.0)));
    20.0 - valley + ridge - stream + 0.6 * (x / 17.0).sin() + 0.5 * (z / 13.0).cos()
}

#[test]
#[ignore = "tool: makes a project to look at road structures in"]
fn make_road_structures_project() {
    let Some(parent) = std::env::var_os("AXCENITY_STRUCTURES_PROJECT") else {
        eprintln!("skipped: set AXCENITY_STRUCTURES_PROJECT to a parent folder");
        return;
    };
    let parent = std::path::PathBuf::from(parent);
    std::fs::create_dir_all(&parent).unwrap();
    let folder = axcenity_project::create_project(&parent, "Road Structures").unwrap();
    let mut app = EditorApp::new(Some(&folder));
    // The terrain's flat ground is a quarter of the way up, at Y = -50 + 50.
    let bottom = -0.25 * HEIGHT;
    let mut data = TerrainData::flat(SAMPLES, SAMPLES, 0.0).unwrap();
    let all = data.bounds();
    let heights = data.heights_mut_in(all);
    let cell = SIZE / (SAMPLES - 1) as f32;
    for z in 0..SAMPLES {
        for x in 0..SAMPLES {
            let (wx, wz) = (x as f32 * cell - SIZE / 2.0, z as f32 * cell - SIZE / 2.0);
            heights[z * SAMPLES + x] = (ground(wx, wz) - bottom) / HEIGHT;
        }
    }
    let terrain = app
        .insert_terrain(
            Vector3::new(SIZE, HEIGHT, SIZE),
            data,
            Preset::RollingHills,
            None,
        )
        .unwrap();
    assert!(app.world.terrain(terrain).is_some());
    let draw =
        |app: &mut EditorApp, points: [Vec3; 2]| app.draw_road(PathPreset::Road, &points).unwrap();
    // Every kind of bridge over the valley, from the flat ground each side.
    app.road_draw.elevation = Elevation::Bridge;
    app.road_draw.height = 2.0;
    app.road_draw.ramps = true;
    // `AXCENITY_STRUCTURES_ONLY` (bridge kinds, comma separated): just
    // those bridges, a lighter project for a renderer with little memory.
    let only = std::env::var("AXCENITY_STRUCTURES_ONLY").ok();
    let wanted = |kind: BridgeKind| {
        only.as_deref()
            .is_none_or(|only| only.split(',').any(|k| k.trim() == kind.name()))
    };
    for (k, kind) in BridgeKind::ALL.into_iter().enumerate() {
        if !wanted(kind) {
            continue;
        }
        app.road_draw.bridge = kind;
        let x = -450.0 + 180.0 * k as f32;
        draw(
            &mut app,
            [Vec3::new(x, 20.0, -500.0), Vec3::new(x, 20.0, -100.0)],
        );
    }
    // And a girder bridge over the valley between embankments 10 over
    // the flat ground, at x = 0: its abutments stand on precast panel
    // walls. Drawn as a bridge, so its first Apply leaves the valley, and
    // then the stretches either side made embankments and applied again.
    if wanted(BridgeKind::Girder) {
        app.road_draw.bridge = BridgeKind::Girder;
        app.road_draw.height = 10.0;
        let road = app
            .draw_road(
                PathPreset::Road,
                &[
                    Vec3::new(0.0, 20.0, -500.0),
                    Vec3::new(0.0, 20.0, -360.0),
                    Vec3::new(0.0, 20.0, -240.0),
                    Vec3::new(0.0, 20.0, -100.0),
                ],
            )
            .unwrap();
        // The bridge is the stretch from z = -360 to -240.
        let spline = app.world.get(road).and_then(|r| r.parent()).unwrap();
        let points: Vec<InstanceId> = app.world.get(spline).unwrap().children().to_vec();
        let bridge = Value::EnumItem(EnumItem {
            enum_name: "RoadElevation".to_owned(),
            item: "Bridge".to_owned(),
        });
        for point in points {
            let Some(instance) = app.world.get(point) else {
                continue;
            };
            let (Some(Value::Vector3(at)), Some(elevation)) = (
                instance.property("Position"),
                instance.property("Elevation"),
            ) else {
                continue;
            };
            if *elevation == bridge && (at.z + 360.0).abs() > 1.0 {
                let embankment = Value::EnumItem(EnumItem {
                    enum_name: "RoadElevation".to_owned(),
                    item: "Embankment".to_owned(),
                });
                app.world
                    .set_property(point, "Elevation", embankment)
                    .unwrap();
            }
        }
        app.apply_terrain_path(road);
        app.road_draw.height = 2.0;
    }
    if only.is_some() {
        app.generate_frame();
        assert!(app.save(), "saved");
        eprintln!("made {}", folder.display());
        return;
    }
    // Both tunnels through the ridge.
    app.road_draw.elevation = Elevation::Tunnel;
    app.road_draw.height = 2.0;
    for (kind, x) in [(TunnelKind::Mountain, -200.0), (TunnelKind::Box, 200.0)] {
        app.road_draw.tunnel = kind;
        draw(
            &mut app,
            [Vec3::new(x, 20.0, 60.0), Vec3::new(x, 20.0, 500.0)],
        );
    }
    // A causeway with stone sides and guardrails.
    app.road_draw.elevation = Elevation::Embankment;
    app.road_draw.height = 9.0;
    let causeway = draw(
        &mut app,
        [Vec3::new(-300.0, 20.0, 0.0), Vec3::new(300.0, 20.0, 0.0)],
    );
    let guardrail = Value::EnumItem(EnumItem {
        enum_name: "TerrainPathBarrier".to_owned(),
        item: "Guardrail".to_owned(),
    });
    app.world
        .set_property(causeway, "Barrier", guardrail.clone())
        .unwrap();
    let riprap = Value::EnumItem(EnumItem {
        enum_name: "TerrainPathEmbankment".to_owned(),
        item: "Riprap".to_owned(),
    });
    app.world
        .set_property(causeway, "EmbankmentSides", riprap)
        .unwrap();
    // Raised roads over the two streams, applied: one with a box culvert,
    // one with gabion sides.
    app.road_draw.height = 5.0;
    let item = |e: &str, i: &str| {
        Value::EnumItem(EnumItem {
            enum_name: e.to_owned(),
            item: i.to_owned(),
        })
    };
    for (x, property, value) in [
        (400.0, "Culverts", item("TerrainPathCulvert", "Box")),
        (
            -400.0,
            "EmbankmentSides",
            item("TerrainPathEmbankment", "Gabions"),
        ),
    ] {
        let road = draw(
            &mut app,
            [
                Vec3::new(x - 90.0, 20.0, 110.0),
                Vec3::new(x + 90.0, 20.0, 110.0),
            ],
        );
        app.world
            .set_property(road, "Barrier", guardrail.clone())
            .unwrap();
        app.world.set_property(road, property, value).unwrap();
        app.apply_terrain_path(road);
    }
    app.generate_frame();
    // (Material files are written at most once a second.)
    std::thread::sleep(std::time::Duration::from_millis(1100));
    app.generate_frame();
    let problems: Vec<&str> = app
        .output
        .lines()
        .iter()
        .map(|line| line.text.as_str())
        .collect();
    eprintln!("output: {problems:#?}");
    assert!(app.save(), "saved");
    // The same at night, for the tunnels' lights.
    let night = parent.join("Road Structures Night");
    let _ = std::fs::remove_dir_all(&night);
    copy_folder(&folder, &night);
    let lighting = app.world.service(ClassName::Lighting).unwrap();
    app.world
        .set_property(lighting, "ClockTime", Value::Number(22.0))
        .unwrap();
    axcenity_project::save_world(&night, &app.world).unwrap();
    eprintln!("made {} and {}", folder.display(), night.display());
}

fn copy_folder(from: &std::path::Path, to: &std::path::Path) {
    std::fs::create_dir_all(to).unwrap();
    for entry in std::fs::read_dir(from).unwrap() {
        let entry = entry.unwrap();
        let target = to.join(entry.file_name());
        if entry.file_type().unwrap().is_dir() {
            copy_folder(&entry.path(), &target);
        } else {
            std::fs::copy(entry.path(), target).unwrap();
        }
    }
}
