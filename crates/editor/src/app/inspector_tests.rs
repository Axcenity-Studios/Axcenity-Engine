//! The inspector overhaul's edits that reach past one property: a Weather's
//! preset, picked in its section's header, sets the weather and the
//! Workspace's wind as one undo step.

use axcenity_core::{ClassName, Value, Vector3};

use super::*;
use crate::properties::Edit;

#[test]
fn a_weather_preset_sets_the_weather_and_the_wind_as_one_undo_step() {
    let mut app = EditorApp::new(None);
    let weather = app.world.create(ClassName::Weather).unwrap();
    let lighting = app.world.lighting();
    app.world.set_parent(weather, Some(lighting)).unwrap();
    app.history.seal();
    let wind = |app: &EditorApp| {
        app.world
            .get(app.world.workspace())
            .and_then(|workspace| workspace.property("GlobalWind").cloned())
    };
    let before = wind(&app);

    app.apply(weather, Edit::WeatherPreset("Blizzard"));
    let blizzard = axcenity_core::weather::weather_preset("Blizzard").unwrap();
    let get = |app: &EditorApp, name| app.world.get(weather).unwrap().property(name).cloned();
    assert_eq!(
        get(&app, "SnowCover"),
        Some(Value::Number(blizzard.snow_cover))
    );
    assert_eq!(
        get(&app, "Intensity"),
        Some(Value::Number(blizzard.intensity))
    );
    let [x, y, z] = blizzard.wind;
    assert_eq!(wind(&app), Some(Value::Vector3(Vector3::new(x, y, z))));
    assert_eq!(
        app.history.undo_label(),
        Some("Use preset Blizzard of Weather")
    );

    // One step puts both back.
    app.undo();
    assert_eq!(get(&app, "SnowCover"), Some(Value::Number(0.0)));
    assert_eq!(wind(&app), before);
}

/// A probe's Bake Probes button asks for the same bake as the ribbon's.
#[test]
fn bake_probes_in_properties_asks_for_the_ribbons_bake() {
    let mut app = EditorApp::new(None);
    let probe = app.world.create(ClassName::LightProbeVolume).unwrap();
    app.world
        .set_parent(probe, Some(app.world.workspace()))
        .unwrap();
    app.apply(probe, Edit::BakeProbes);
    assert!(app.bake_probes_asked);
}
