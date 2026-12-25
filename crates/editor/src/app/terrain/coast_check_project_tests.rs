//! A tool, not a test, for the Coast tool's engine sheet (check branch
//! only, never merged): rough land meeting a sea, then a gentle beach,
//! cliffs and a cove shaped with the Coast tool, clicked as a person
//! clicks them. Writes `views.txt` beside the project.
//!
//! `AXCENITY_TERRAIN_CHECK=<parent folder> cargo test -p axcenity-editor
//! --bin axcenity-editor -- --ignored make_coast_check_project`

use super::*;
use axcenity_terrain::coast::Shore;

fn smooth(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// Where the waterline is before any tool (world Z off the middle) at `x`:
/// wandering east to west, and an inlet round x = 0 where a stream valley
/// meets the sea.
fn waterline(x: f32) -> f32 {
    6.0 * (x / 41.0).sin() + 4.0 * (x / 23.0).cos() + 48.0 * (-(x / 42.0).powi(4)).exp()
}

/// The ground over the sea's level before any tool: a low plain in the
/// west, high land in the east, headlands either side of the inlet.
fn ground(x: f32, z: f32) -> f32 {
    let d = z - waterline(x);
    let east = smooth((x - 40.0) / 80.0);
    let west = smooth((-x - 60.0) / 60.0);
    let valley = (-(x / 30.0).powi(2)).exp();
    let top = (24.0 + 8.0 * east) * (1.0 - west) + 7.0 * west;
    let top = top * (1.0 - 0.7 * valley);
    let ramp = 14.0 * (1.0 - west) + 60.0 * west;
    let rough = 1.3 * (x / 13.0 + z / 29.0).sin() + 0.9 * (z / 17.0 - x / 37.0).cos();
    if d >= 0.0 {
        top * (1.0 - (-d / ramp).exp()) + rough * smooth(d / 20.0) + 0.02 * d.min(150.0)
    } else {
        let slope = 0.06 * west + 0.35 * (1.0 - west);
        -(-d * slope).min(14.0) + 0.5 * rough
    }
}

#[test]
#[ignore = "tool: makes a project to look at the Coast tool in"]
fn make_coast_check_project() {
    let Some(parent) = std::env::var_os("AXCENITY_TERRAIN_CHECK") else {
        eprintln!("skipped: set AXCENITY_TERRAIN_CHECK to a parent folder");
        return;
    };
    let parent = std::path::PathBuf::from(parent);
    std::fs::create_dir_all(&parent).unwrap();
    let folder = axcenity_project::create_project(&parent, "Coast Check").unwrap();
    let mut app = EditorApp::new(Some(&folder));
    app.terrain_action(TerrainAction::Create {
        width: 512.0,
        length: 512.0,
        height: 96.0,
        samples: 513,
    });
    let terrain = app.terrain.target.expect("the new terrain is the target");
    let placement = Placement::of(app.world.get(terrain).unwrap()).unwrap();
    let p = placement.position;
    let sea = p.y + 24.0;
    {
        let data = app.world.terrain_mut(terrain).unwrap();
        let (size_x, size_z) = data.size();
        let heights = data.heights_mut_in(axcenity_core::SampleRect::new(0, 0, size_x, size_z));
        for z in 0..size_z {
            for x in 0..size_x {
                let (wx, wz) = (x as f32 - 256.0, z as f32 - 256.0);
                heights[z * size_x + x] = placement.height_of(sea + ground(wx, wz)).clamp(0.0, 1.0);
            }
        }
    }
    // Sand for the beaches, painted only where the Coast tool paints it.
    app.terrain_action(TerrainAction::AddLayer(crate::terrain_studio::SAND));
    let sand = *axcenity_terrain::materials::layers(&app.world, terrain)
        .last()
        .unwrap();
    app.world
        .set_property(sand, "RuleStrength", Value::Number(0.0))
        .unwrap();
    for layer in axcenity_terrain::materials::layers(&app.world, terrain) {
        app.world
            .set_property(layer, "ShoreWetness", Value::Number(1.2))
            .unwrap();
    }
    app.world
        .set_property(terrain, "Water", Value::Bool(true))
        .unwrap();
    app.world
        .set_property(terrain, "WaterLevel", Value::Number(f64::from(sea)))
        .unwrap();
    let at = |app: &EditorApp, x: f32, z: f32| {
        let data = app.world.terrain(terrain).unwrap();
        Vec3::new(
            p.x + x,
            placement.ground_y(data, p.x + x, p.z + z).unwrap(),
            p.z + z,
        )
    };
    let pointer = |point: Vec3, pressed: bool, released: bool| TerrainPointer {
        point: Some(point),
        pressed,
        down: pressed,
        released,
        seconds: 1.0 / 60.0,
        ..Default::default()
    };
    let click = |app: &mut EditorApp, x: f32, z: f32| {
        let point = at(app, x, z);
        app.terrain_pointer(pointer(point, true, false));
        app.terrain_pointer(pointer(point, false, true));
    };
    // Each coast clicked along the waterline every `step` units of X,
    // then a second click on the last point.
    let coast = |app: &mut EditorApp, from: f32, to: f32, step: f32, label: &str| {
        let count = ((to - from).abs() / step).round().max(1.0) as usize;
        for i in 0..=count {
            let x = from + (to - from) * i as f32 / count as f32;
            click(app, x, waterline(x));
        }
        click(app, to, waterline(to));
        for line in app.output.lines() {
            eprintln!("output: {}", line.text);
        }
        assert_eq!(app.history.undo_label(), Some(label), "{label}");
    };
    app.terrain.pick(Some(TerrainTool::Coast));
    // A gentle beach along the low plain in the west.
    app.terrain.coast.shore = Shore::Beach;
    app.terrain.coast.width = 40.0;
    coast(&mut app, -235.0, -95.0, 20.0, "Shape Beach");
    // Cliffs along the high land in the east.
    app.terrain.coast.shore = Shore::Cliff;
    app.terrain.coast.height = 26.0;
    coast(&mut app, 95.0, 235.0, 20.0, "Shape Cliff");
    // The cove: cliffs round both headlands into the inlet, a small beach
    // at its back.
    app.terrain.coast.shore = Shore::Beach;
    app.terrain.coast.width = 20.0;
    coast(&mut app, -30.0, 30.0, 10.0, "Shape Beach");
    app.terrain.coast.shore = Shore::Cliff;
    app.terrain.coast.height = 16.0;
    coast(&mut app, -88.0, -34.0, 6.0, "Shape Cliff");
    coast(&mut app, 34.0, 88.0, 6.0, "Shape Cliff");
    assert!(app.save(), "saved");
    let g = |app: &EditorApp, x: f32, z: f32| at(app, x, z).y;
    let view = |name: &str, eye: (f32, f32, f32), look: (f32, f32, f32)| {
        format!(
            "{name}:{:.1},{:.1},{:.1}:{:.1},{:.1},{:.1}",
            p.x + eye.0,
            eye.1,
            p.z + eye.2,
            p.x + look.0,
            look.1,
            p.z + look.2
        )
    };
    let shore = |x: f32| waterline(x);
    let views = [
        view(
            "beach-eye",
            (
                -110.0,
                g(&app, -110.0, shore(-110.0) + 14.0) + 3.0,
                shore(-110.0) + 14.0,
            ),
            (-200.0, sea + 1.0, shore(-200.0) - 4.0),
        ),
        view(
            "beach-high",
            (-160.0, sea + 40.0, shore(-160.0) - 70.0),
            (-160.0, sea, shore(-160.0) + 10.0),
        ),
        view(
            "cliffs-sea",
            (110.0, sea + 4.0, shore(110.0) - 60.0),
            (190.0, sea + 12.0, shore(190.0)),
        ),
        view(
            "cliffs-top",
            (
                120.0,
                g(&app, 120.0, shore(120.0) + 6.0) + 3.0,
                shore(120.0) + 6.0,
            ),
            (200.0, sea + 8.0, shore(200.0) - 10.0),
        ),
        view(
            "cove-high",
            (0.0, sea + 55.0, shore(0.0) - 120.0),
            (0.0, sea, shore(0.0) - 10.0),
        ),
        view(
            "cove-eye",
            (
                -6.0,
                g(&app, -6.0, shore(-6.0) + 10.0) + 3.0,
                shore(-6.0) + 10.0,
            ),
            (10.0, sea + 4.0, shore(0.0) - 60.0),
        ),
    ];
    std::fs::write(parent.join("views.txt"), views.join(";")).unwrap();
    eprintln!("made {} and views.txt", folder.display());
}
