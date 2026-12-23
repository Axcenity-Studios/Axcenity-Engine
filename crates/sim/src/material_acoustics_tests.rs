//! A part's material file says how it treats sound (`soundInsulation`,
//! `soundAbsorption`), over its `Material`'s values: for the walls in
//! front of a sound and for the room's echo.

use std::path::PathBuf;

use axcenity_assets::Assets;
use axcenity_core::sound::{SoundAction, insulation_walls, wall_weight};
use axcenity_core::{ClassName, InstanceId, Material, Value, Vector3, World};

use crate::{Acoustics, hear_one_shots};

/// A project folder holding `files` (path, text), fresh for `name`.
fn project(name: &str, files: &[(&str, &str)]) -> PathBuf {
    let folder = std::env::temp_dir().join(format!(
        "axcenity-material-acoustics-{name}-{}",
        axcenity_platform::process_id()
    ));
    let _ = std::fs::remove_dir_all(&folder);
    for (path, text) in files {
        let path = folder.join(path);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, text).unwrap();
    }
    folder
}

const DRYWALL: &str = "assets/materials/drywall.material.json";
const PANEL: &str = "assets/materials/panel.material.json";
const PADDED: &str = "assets/materials/padded.material.json";

fn materials(name: &str) -> (PathBuf, Assets) {
    let folder = project(
        name,
        &[
            (
                DRYWALL,
                r#"{ "soundAbsorption": 0.05, "soundInsulation": 36 }"#,
            ),
            (
                PANEL,
                r#"{ "soundAbsorption": 0.85, "soundInsulation": 10 }"#,
            ),
            // Builds on drywall and only softens it.
            (
                PADDED,
                r#"{ "base": "assets/materials/drywall.material.json", "soundAbsorption": 0.4 }"#,
            ),
        ],
    );
    let assets = Assets::new(&folder);
    (folder, assets)
}

fn part(world: &mut World, at: Vector3, size: Vector3, variant: Option<&str>) -> InstanceId {
    let part = world.create(ClassName::Part).unwrap();
    world.set_parent(part, Some(world.workspace())).unwrap();
    for (name, value) in [
        ("Position", Value::Vector3(at)),
        ("Size", Value::Vector3(size)),
        ("Anchored", Value::Bool(true)),
        ("Material", Value::Material(Material::Concrete)),
        (
            "MaterialVariant",
            Value::String(variant.unwrap_or("").into()),
        ),
    ] {
        world.set_property(part, name, value).unwrap();
    }
    part
}

/// The walls a step 6 units past a wall of `variant` counts.
fn through(assets: &Assets, variant: Option<&str>) -> f32 {
    let mut world = World::new();
    part(
        &mut world,
        Vector3::new(5.0, 5.0, 0.0),
        Vector3::new(0.5, 10.0, 40.0),
        variant,
    );
    let mut actions = [SoundAction::PlayAt {
        sound_id: "step.ogg".into(),
        position: Vector3::new(11.0, 0.0, 0.0),
        volume: 1.0,
        speed: 1.0,
        min_distance: 8.0,
        max_distance: 100.0,
        group: None,
        walls: 0.0,
        struck: None,
        reverb: None,
    }];
    hear_one_shots(
        &world,
        assets,
        Vector3::new(0.0, 3.0, 0.0),
        &[],
        &mut actions,
    );
    match &actions[0] {
        SoundAction::PlayAt { walls, .. } => *walls,
        _ => unreachable!(),
    }
}

#[test]
fn a_material_files_insulation_counts_for_the_wall_whatever_its_material() {
    let (folder, assets) = materials("insulation");
    let concrete = through(&assets, None);
    assert!(
        (concrete - wall_weight(Some(Material::Concrete), 0.5)).abs() < 1e-4,
        "{concrete}"
    );
    let drywall = through(&assets, Some(DRYWALL));
    assert!((drywall - insulation_walls(36.0)).abs() < 1e-4, "{drywall}");
    // A panel lets most through; an instance keeps its base's insulation.
    let panel = through(&assets, Some(PANEL));
    assert!(panel < drywall / 3.0, "{panel} {drywall}");
    assert!((through(&assets, Some(PADDED)) - drywall).abs() < 1e-4);
    // A file that can't be read leaves it to the Material.
    let missing = through(&assets, Some("assets/materials/none.material.json"));
    assert!((missing - concrete).abs() < 1e-4, "{missing}");
    let _ = std::fs::remove_dir_all(folder);
}

/// The reverb tail of a closed box 12 units across whose walls are
/// `variant`.
fn ring(assets: &Assets, variant: Option<&str>) -> f64 {
    let mut world = World::new();
    let service = world.sound_service();
    world
        .set_property(service, "AutoReverb", Value::Bool(true))
        .unwrap();
    for axis in 0..3 {
        for sign in [-1.0, 1.0] {
            let mut at = [0.0; 3];
            at[axis] = sign * 6.5;
            let mut size = [14.0; 3];
            size[axis] = 1.0;
            part(
                &mut world,
                Vector3::new(at[0], at[1], at[2]),
                Vector3::new(size[0], size[1], size[2]),
                variant,
            );
        }
    }
    Acoustics::default()
        .step(&world, assets, Vector3::new(0.0, 0.0, 0.0))
        .room
        .expect("a closed room rings")
        .reverb
        .decay_time
}

#[test]
fn a_material_files_absorption_shortens_the_rooms_echo() {
    let (folder, assets) = materials("absorption");
    let bare = ring(&assets, None);
    let drywall = ring(&assets, Some(DRYWALL));
    let panelled = ring(&assets, Some(PANEL));
    let padded = ring(&assets, Some(PADDED));
    // Concrete (0.04) rings longest, drywall (0.05) a little less, padding
    // (0.4) and panels (0.85) hardly at all.
    assert!(
        bare > drywall && drywall > padded * 3.0,
        "{bare} {drywall} {padded}"
    );
    assert!(padded > panelled, "{padded} {panelled}");
    let _ = std::fs::remove_dir_all(folder);
}
