//! A Station selected (`transit_station_card.rs`): its card names it, the
//! lines that stop there and their wait, and Move puts it elsewhere on a
//! track in one step, the line still stopping there.

use axcenity_render::glam::Vec3;

use super::transit_train_card_tests::{card_texts_of, running_line};
use super::*;
use crate::viewport::line_tool::LineToolAction;

fn position(app: &EditorApp, id: InstanceId) -> Vec3 {
    let p = app
        .world
        .get(id)
        .and_then(|i| i.property("Position"))
        .and_then(Value::as_vector3)
        .unwrap();
    Vec3::new(p.x, p.y, p.z)
}

/// A click on its platforms where no train stands picks the Station, and
/// its card says its name, the line stopping there, its wait and Move.
#[test]
fn a_clicked_platform_picks_its_station_and_says_what_stops_there() {
    let (mut app, line) = running_line("station-card");
    let station = app.line_stations(line)[1];
    let middle = position(&app, station);
    // Its platforms' far end, where no train of the line is (they're
    // moved off it first, wherever the clock has them).
    for train in app.world.all_of(ClassName::Model).collect::<Vec<_>>() {
        if app
            .world
            .get(train)
            .is_some_and(|i| i.name().starts_with("Train "))
        {
            for part in app.world.all_below(train, |c| c == ClassName::MeshPart) {
                let _ = app.world.set_property(
                    part,
                    "Position",
                    Value::Vector3(axcenity_core::Vector3::new(0.0, -500.0, 0.0)),
                );
            }
        }
    }
    let ray = axcenity_scene::Ray {
        origin: Vec3::new(middle.x + 100.0, middle.y + 500.0, middle.z),
        direction: Vec3::new(0.0, -1.0, 0.0),
    };
    let hit = axcenity_scene::pick_hit(&app.world, ray, None).expect("its platforms");
    let hit = app
        .viewport
        .train_in_station(&app.world, ray, hit, |_| false);
    assert_eq!(
        crate::splines::drawn_of(&app.world, hit.part),
        station,
        "a click there picks the station"
    );

    app.select_from_viewport(Some(station));
    assert_eq!(app.picked_station(), Some(station));
    let lines = app.stop_lines(station);
    assert_eq!(lines.len(), 1);
    assert_eq!(lines[0].0, line);
    let texts = card_texts_of(&mut app, |app, ui| app.station_card(ui));
    let has = |want: &str| texts.iter().any(|t| t.contains(want));
    assert!(has("Lines that stop here"), "{texts:?}");
    assert!(has(&lines[0].1.name), "the line: {texts:?}");
    assert!(
        has("Trains wait ") && has("at every station of"),
        "{texts:?}"
    );
    assert!(has("Move"), "{texts:?}");

    // Nothing for the line itself.
    app.select_from_viewport(Some(line));
    assert!(card_texts_of(&mut app, |app, ui| app.station_card(ui)).is_empty());
}

/// Move, then a click further along the track: the station is there in
/// one undo step, and the line still stops at it.
#[test]
fn move_puts_the_station_where_the_track_is_clicked() {
    let (mut app, line) = running_line("station-move");
    let stations = app.line_stations(line);
    let station = stations[1];
    let from = position(&app, station);
    app.select_from_viewport(Some(station));
    app.start_moving_station(station);
    app.follow_station_move();
    assert!(
        app.transit
            .view
            .as_ref()
            .is_some_and(|v| v.adding && !v.tracks.is_empty())
    );
    // 150 m nearer the first station, on the track.
    let to = Vec3::new(from.x - 150.0 / 0.35, from.y, from.z);
    app.viewport.line_tool.point_at_track(to);
    app.follow_station_move();
    let ghost = app
        .transit
        .view
        .as_ref()
        .and_then(|v| v.ghost.clone())
        .expect("a ghost");
    assert!(ghost.fits, "{ghost:?}");
    assert!(ghost.words.contains("Click to move"), "{ghost:?}");
    app.line_tool_action(LineToolAction::AddStop(to));
    assert_eq!(app.transit.moving_station, None, "done moving");
    let now = position(&app, station);
    assert!((now.x - to.x).abs() < 2.0, "{from} -> {now}, wanted {to}");
    assert_eq!(
        app.stop_lines(station).len(),
        1,
        "the line still stops there"
    );
    assert_eq!(app.line_stations(line), stations);
    let name = app.station_name(station);
    assert_eq!(
        app.history.undo_label(),
        Some(format!("Move {name}").as_str())
    );
    app.undo();
    assert!((position(&app, station).x - from.x).abs() < 0.01);
}

/// Too near the other station, it isn't moved, the ghost says why, and
/// Esc stops moving it.
#[test]
fn a_move_onto_another_station_is_refused() {
    let (mut app, line) = running_line("station-move-refused");
    let stations = app.line_stations(line);
    let (first, second) = (stations[0], stations[1]);
    let from = position(&app, second);
    let onto = position(&app, first);
    app.select_from_viewport(Some(second));
    app.start_moving_station(second);
    let to = Vec3::new(onto.x + 20.0, from.y, from.z);
    app.viewport.line_tool.point_at_track(to);
    app.follow_station_move();
    let ghost = app
        .transit
        .view
        .as_ref()
        .and_then(|v| v.ghost.clone())
        .expect("a ghost");
    assert!(!ghost.fits, "{ghost:?}");
    app.line_tool_action(LineToolAction::AddStop(to));
    assert_eq!(app.transit.moving_station, Some(second), "still moving it");
    assert!((position(&app, second).x - from.x).abs() < 0.01);
    app.line_tool_action(LineToolAction::Done);
    assert_eq!(app.transit.moving_station, None);
}
