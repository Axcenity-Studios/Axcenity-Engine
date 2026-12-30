//! A Train inserted on its own says it isn't on a line, and makes one
//! from the stations on its track in one click (the metro walk,
//! 2026-12-30).

use axcenity_core::{ClassName, EnumItem, Value, Vector3};
use axcenity_procedural::rail::station;
use axcenity_procedural::transit;

use super::transit_pill_tests::adding_on_a_track;
use super::transit_train_card_tests::card_texts_of;
use super::*;

fn lines(app: &EditorApp) -> Vec<InstanceId> {
    let workspace = app.world.workspace();
    app.world
        .all_below(workspace, |class| class == ClassName::TransitLine)
}

#[test]
fn a_loose_train_says_it_isnt_on_a_line_and_makes_one_from_its_stations() {
    let end = 1400.0;
    let mut app = adding_on_a_track(end, "loose-train");
    app.end_transit_step();
    let railway = transit::railways(&app.world)[0].0;
    let first = station::station_at(&mut app.world, railway, 300.0, "Station 1");
    let second = station::station_at(&mut app.world, railway, 1100.0, "Station 2");
    let train = app.world.create(ClassName::Train).unwrap();
    let workspace = app.world.workspace();
    let _ = app.world.set_property(
        train,
        "Position",
        Value::Vector3(Vector3::new(600.0, 0.0, 0.0)),
    );
    let _ = app.world.set_property(
        train,
        "Stock",
        Value::EnumItem(EnumItem {
            enum_name: "TrainStock".to_owned(),
            item: "Metro".to_owned(),
        }),
    );
    let _ = app.world.set_property(train, "Cars", Value::Number(3.0));
    app.world.set_parent(train, Some(workspace)).unwrap();
    app.generate_frame();
    app.history.seal();
    assert_eq!(app.loose_train_stations(train), vec![first, second]);

    app.selected = Some(train);
    app.selection = vec![train];
    let texts = card_texts_of(&mut app, |app, ui| app.loose_train_card(ui));
    assert!(
        texts.iter().any(|t| t == "This train isn't on a line"),
        "{texts:?}"
    );
    assert!(
        texts.iter().any(|t| t == "Make a line from these stations"),
        "{texts:?}"
    );
    let had = lines(&app);
    let line = app.make_line_from_train(train).expect("a line made");
    assert_eq!(lines(&app).len(), had.len() + 1);
    let stops = transit::stops_of(&app.world, line);
    let at: Vec<_> = stops
        .iter()
        .map(
            |&stop| match app.world.get(stop).unwrap().property("Station") {
                Some(Value::Instance(station)) => *station,
                _ => None,
            },
        )
        .collect();
    assert_eq!(
        at,
        vec![Some(first), Some(second)],
        "in order along the track"
    );
    let settings = transit::LineSettings::of(&app.world, line).unwrap();
    assert_eq!(
        settings.mode,
        transit::Mode::Metro,
        "metro stock, a metro line"
    );
    assert_eq!(settings.cars, 3, "as long as the train was");
    assert!(
        app.world.get(train).is_none(),
        "the line runs its own trains"
    );
    assert_eq!(app.selected, Some(line));
    assert_eq!(app.edited_line(), Some(line));
    assert!(!app.transit.adding, "both stations are on it already");
    assert_eq!(
        app.history.undo_label(),
        Some("Make a line from these stations")
    );
    // One undo puts the train back and the line away.
    app.undo();
    assert!(app.world.get(train).is_some());
    assert_eq!(lines(&app), had);
}

/// The metro walk: the Station button's station was called "Station"
/// (the next "Station3") with an empty Station name, and its platform
/// length showed a bare "400.0". Now they're Station 1 and Station 2
/// (the length is a length: `properties/lengths.rs`).
#[test]
fn the_station_button_names_its_stations_and_lengths_are_lengths() {
    let project = super::tests::copy_of_example("part", "station-names");
    let mut app = EditorApp::new(Some(&project));
    let stations = |app: &EditorApp| {
        let workspace = app.world.workspace();
        app.world
            .all_below(workspace, |class| class == ClassName::Station)
    };
    app.insert_road_sign(crate::tree::Insertable::Station);
    app.insert_road_sign(crate::tree::Insertable::Station);
    let names: Vec<(String, Option<Value>)> = stations(&app)
        .into_iter()
        .map(|id| {
            let station = app.world.get(id).unwrap();
            (
                station.name().to_owned(),
                station.property("StationName").cloned(),
            )
        })
        .collect();
    assert_eq!(
        names,
        vec![
            (
                "Station 1".to_owned(),
                Some(Value::String("Station 1".to_owned()))
            ),
            (
                "Station 2".to_owned(),
                Some(Value::String("Station 2".to_owned()))
            ),
        ]
    );
}
