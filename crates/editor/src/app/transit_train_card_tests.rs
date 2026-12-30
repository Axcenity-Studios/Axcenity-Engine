//! A line's train selected (`transit_train_card.rs`): its card says which
//! line it is on and where it is, and makes it longer, slower or one
//! fewer in one step each.

use axcenity_procedural::transit::{self, Mode};
use axcenity_render::glam::Vec3;

use super::*;
use crate::viewport::road::RoadAction;

/// A metro line on a straight double track 1200 m long with two
/// stations, its trains made.
pub(super) fn running_line(name: &str) -> (EditorApp, InstanceId) {
    let project = super::tests::copy_of_example("roads", name);
    let mut app = EditorApp::new(Some(&project));
    app.insert_transit_line(Mode::Metro);
    app.transit.in_properties = true;
    app.start_drawing_track();
    let end = 1200.0 / 0.35;
    app.road_action(RoadAction::Finish(vec![
        Vec3::new(0.0, 0.0, 0.0),
        Vec3::new(end, 0.0, 0.0),
    ]));
    app.follow_transit_steps();
    let line = app.edited_line().expect("the line");
    app.add_transit_stop(Vec3::new(end * 0.2, 0.0, 0.0))
        .expect("station 1");
    app.add_transit_stop(Vec3::new(end * 0.8, 0.0, 0.0))
        .expect("station 2");
    app.end_transit_step();
    app.history.seal();
    app.generate_frame();
    (app, line)
}

fn trains_of(app: &EditorApp, line: InstanceId) -> Vec<InstanceId> {
    app.world
        .get(line)
        .unwrap()
        .children()
        .iter()
        .copied()
        .filter(|&c| {
            app.world
                .get(c)
                .is_some_and(|i| i.class() == ClassName::Model && i.name().starts_with("Train "))
        })
        .collect()
}

fn platform_of(app: &EditorApp, station: InstanceId) -> f64 {
    app.world
        .get(station)
        .unwrap()
        .property("PlatformLength")
        .and_then(Value::as_number)
        .unwrap()
}

fn card_texts(app: &mut EditorApp) -> Vec<String> {
    card_texts_of(app, |app, ui| app.train_card(ui))
}

/// What a card of Properties drew, as text.
pub(super) fn card_texts_of(
    app: &mut EditorApp,
    card: impl Fn(&mut EditorApp, &mut egui::Ui),
) -> Vec<String> {
    let ctx = crate::theme::test_context();
    let mut texts = Vec::new();
    for _ in 0..2 {
        let output = crate::theme::run(&ctx, egui::RawInput::default(), |ui| {
            card(app, ui);
        });
        texts.clear();
        fn walk(shape: &egui::Shape, found: &mut Vec<String>) {
            match shape {
                egui::Shape::Text(text) => found.push(text.galley.text().to_owned()),
                egui::Shape::Vec(shapes) => shapes.iter().for_each(|s| walk(s, found)),
                _ => {}
            }
        }
        for clipped in &output.shapes {
            walk(&clipped.shape, &mut texts);
        }
    }
    texts
}

/// The 2026-12-30 walk: a train picked showed only Streaming, Pivot,
/// Attributes and Tags. Now its card says which line it's on, how long it
/// is, its speed and where it goes next, with Ride it.
#[test]
fn a_picked_train_says_its_line_cars_speed_and_next_station() {
    let (mut app, line) = running_line("train-card");
    let trains = trains_of(&app, line);
    assert!(!trains.is_empty(), "the line made its trains");
    let train = trains[0];
    assert_eq!(app.line_train_of(train), Some((line, train, 0)));
    let car = app
        .world
        .get(train)
        .unwrap()
        .children()
        .first()
        .copied()
        .unwrap();
    assert_eq!(
        app.line_train_of(car).map(|(l, t, _)| (l, t)),
        Some((line, train)),
        "a car of it too"
    );
    assert_eq!(app.line_train_of(line), None, "not the line itself");

    let now = app.train_now(line, 0, 0.0).expect("where it is");
    let name = match &now {
        super::transit_train_card::TrainNow::At(name)
        | super::transit_train_card::TrainNow::Next(name) => name.clone(),
    };
    assert!(name.starts_with("Station"), "{now:?}");

    app.select_from_viewport(Some(train));
    let texts = card_texts(&mut app);
    let has = |want: &str| texts.iter().any(|t| t.contains(want));
    assert!(has("Train 1 of "), "{texts:?}");
    assert!(has("Station"), "the next station: {texts:?}");
    assert!(has("Cars") && has("Top speed"), "{texts:?}");
    assert!(has("Ride it") && has("Remove from the line"), "{texts:?}");

    // Nothing for a part of no train.
    app.select_from_viewport(Some(line));
    assert!(card_texts(&mut app).is_empty());
}

/// "Make my train longer": one more car is the line's, its platforms
/// grow with it, one undo step.
#[test]
fn one_more_car_makes_the_lines_trains_and_platforms_longer_in_one_step() {
    let (mut app, line) = running_line("train-card-cars");
    let cars = transit::LineSettings::of(&app.world, line).unwrap().cars;
    let stations = app.line_stations(line);
    assert_eq!(stations.len(), 2);
    let before = platform_of(&app, stations[0]);
    // The card is on its first train, as a click picks it.
    let train = trains_of(&app, line)[0];
    app.select_from_viewport(Some(train));
    app.transit.train_picked = Some((line, 0, train));
    app.set_line_cars(line, cars + 1);
    app.keep_train_picked();
    let picked = app.selected.expect("a train still picked");
    assert_eq!(
        app.line_train_of(picked).map(|(l, _, k)| (l, k)),
        Some((line, 0)),
        "the walk found the card gone: the line made its trains afresh"
    );
    assert_eq!(
        transit::LineSettings::of(&app.world, line).unwrap().cars,
        cars + 1
    );
    let after = platform_of(&app, stations[0]);
    assert!(after > before, "{before} -> {after}");
    let label = format!("Use {}-car trains", cars + 1);
    assert_eq!(app.history.undo_label(), Some(label.as_str()));
    app.undo();
    assert_eq!(
        transit::LineSettings::of(&app.world, line).unwrap().cars,
        cars
    );
    assert_eq!(platform_of(&app, stations[0]), before);
}

/// Remove from the line: the line comes less often so one fewer train
/// runs it; a line of one train can't lose it.
#[test]
fn remove_from_the_line_runs_one_train_fewer() {
    let (mut app, line) = running_line("train-card-remove");
    app.set_line_property(line, "Every", Value::Number(1.0), "Every");
    app.history.seal();
    app.generate_frame();
    let trains = trains_of(&app, line).len();
    assert!(trains >= 3, "{trains}");
    app.select_from_viewport(Some(trains_of(&app, line)[1]));
    assert!(app.remove_line_train(line));
    app.generate_frame();
    assert_eq!(trains_of(&app, line).len(), trains - 1);
    assert_eq!(app.selected, Some(line), "the line stays picked");
    // Down to one, which stays.
    while trains_of(&app, line).len() > 1 {
        assert!(app.remove_line_train(line));
        app.generate_frame();
    }
    assert!(!app.remove_line_train(line));
    assert_eq!(trains_of(&app, line).len(), 1);
}

/// The walk's click on a train standing at a station picked the station:
/// its platforms' box spans the track over the train. A click there picks
/// the train.
#[test]
fn a_click_on_a_train_at_a_station_picks_the_train() {
    let (mut app, line) = running_line("train-card-pick");
    let train = trains_of(&app, line)[0];
    let made_by = |app: &EditorApp, id: InstanceId| {
        axcenity_core::spline::generator_of(&app.world, id)
            .and_then(|g| app.world.get(g))
            .map(|g| g.class())
    };
    let position = |app: &EditorApp, id: InstanceId| {
        app.world
            .get(id)
            .and_then(|i| i.property("Position"))
            .and_then(Value::as_vector3)
            .unwrap()
    };
    // Wherever the clock has it, stand its first car at Station 1: in
    // the platforms' middle, on its own track.
    let station = app.line_stations(line)[0];
    let car = app
        .world
        .all_below(train, |c| c == ClassName::MeshPart)
        .into_iter()
        .find(|&c| app.world.get(c).is_some_and(|i| i.name() == "Car1"))
        .expect("its first car");
    let (at, middle) = (position(&app, car), position(&app, station));
    let standing = axcenity_core::Vector3::new(middle.x, at.y, at.z);
    app.world
        .set_property(car, "Position", Value::Vector3(standing))
        .unwrap();
    let ray = axcenity_scene::Ray {
        origin: Vec3::new(standing.x, standing.y + 500.0, standing.z),
        direction: Vec3::new(0.0, -1.0, 0.0),
    };
    let hit = axcenity_scene::pick_hit(&app.world, ray, None).unwrap();
    assert_eq!(
        made_by(&app, hit.part),
        Some(ClassName::Station),
        "the station's box is over the train"
    );
    let picked = app
        .viewport
        .train_in_station(&app.world, ray, hit, |_| false);
    assert_eq!(picked.part, car, "the train, under it");
    assert_eq!(
        crate::viewport::line_train_model(&app.world, picked.part),
        Some(train),
        "and a click on a car picks its train, not the line"
    );
}

/// A bus line's bus gets the same card, in a bus's words, with no cars.
#[test]
fn a_picked_bus_says_its_line_and_has_no_cars() {
    let project = super::tests::copy_of_example("roads", "bus-card");
    let mut app = EditorApp::new(Some(&project));
    app.insert_transit_line(Mode::Bus);
    let line = app.edited_line().expect("the bus line");
    let bus = app.world.create(ClassName::Model).unwrap();
    app.world.set_name(bus, "Bus 1".to_owned()).unwrap();
    app.world.set_parent(bus, Some(line)).unwrap();
    let seat = app.world.create(ClassName::Part).unwrap();
    app.world.set_parent(seat, Some(bus)).unwrap();
    assert_eq!(app.line_train_of(seat), Some((line, bus, 0)));
    assert_eq!(
        crate::viewport::line_train_model(&app.world, seat),
        Some(bus),
        "a click on it picks the bus"
    );
    app.select_from_viewport(Some(bus));
    let texts = card_texts(&mut app);
    let has = |want: &str| texts.iter().any(|t| t.contains(want));
    assert!(has("Bus 1 of "), "{texts:?}");
    assert!(has("All buses on "), "{texts:?}");
    assert!(!has("Cars"), "{texts:?}");
    assert!(has("Top speed") && has("Ride it"), "{texts:?}");
}
