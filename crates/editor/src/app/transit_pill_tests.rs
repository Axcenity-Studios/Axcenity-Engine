//! The Transit bar along the Scene View's bottom (`transit_pill.rs`):
//! the line's steps, and Done drawing / Done adding / Play where the
//! pointer is.

use axcenity_procedural::transit::{self, Mode};
use axcenity_render::glam::Vec3;

use super::transit_steps::Step;
use super::*;
use crate::viewport::road::RoadAction;

/// Texts the bar drew, with where.
fn frame(
    app: &mut EditorApp,
    ctx: &egui::Context,
    time: &mut f64,
    events: Vec<egui::Event>,
) -> Vec<(String, egui::Rect)> {
    let scene = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1400.0, 800.0));
    *time += 1.0 / 30.0;
    let input = egui::RawInput {
        screen_rect: Some(scene),
        time: Some(*time),
        events,
        ..Default::default()
    };
    let output = crate::theme::run(ctx, input, |ui| {
        let ctx = ui.ctx().clone();
        app.transit_pill(&ctx, scene);
    });
    fn walk(shape: &egui::Shape, found: &mut Vec<(String, egui::Rect)>) {
        match shape {
            egui::Shape::Text(text) => found.push((
                text.galley.text().to_owned(),
                text.galley.rect.translate(text.pos.to_vec2()),
            )),
            egui::Shape::Vec(shapes) => shapes.iter().for_each(|s| walk(s, found)),
            _ => {}
        }
    }
    let mut texts = Vec::new();
    for clipped in &output.shapes {
        walk(&clipped.shape, &mut texts);
    }
    texts
}

/// Clicks `name` in the bar; returns what it drew before the click.
fn click(
    app: &mut EditorApp,
    ctx: &egui::Context,
    time: &mut f64,
    name: &str,
) -> Vec<(String, egui::Rect)> {
    // A new area isn't drawn on its first frame, while it's measured.
    frame(app, ctx, time, Vec::new());
    let texts = frame(app, ctx, time, Vec::new());
    let (_, rect) = texts
        .iter()
        .find(|(t, _)| t == name || t.ends_with(&format!(" {name}")))
        .unwrap_or_else(|| panic!("{name} in {texts:?}"));
    let at = rect.center();
    let button = |pressed| egui::Event::PointerButton {
        pos: at,
        button: egui::PointerButton::Primary,
        pressed,
        modifiers: Default::default(),
    };
    frame(app, ctx, time, vec![egui::Event::PointerMoved(at)]);
    frame(app, ctx, time, vec![button(true)]);
    frame(app, ctx, time, vec![button(false)]);
    texts
}

#[test]
fn the_transit_bar_ends_each_step_where_the_pointer_is() {
    // A project, for the status bar's next step.
    let project = super::tests::copy_of_example("roads", "transit-bar");
    let mut app = EditorApp::new(Some(&project));
    let ctx = crate::theme::test_context();
    let mut time = 1.0;
    // No line being made: no bar.
    assert!(!app.transit_bar_shows());
    assert!(frame(&mut app, &ctx, &mut time, Vec::new()).is_empty());

    app.insert_transit_line(Mode::Metro);
    // The panel is at the top of Properties, as drawing it marks.
    app.transit.in_properties = true;
    let at = app.transit_bar().expect("the bar shows for a new line");
    assert_eq!(at.step, Step::Track);

    // 1. Draw track from the bar; a leg laid, then Done drawing the track.
    click(&mut app, &ctx, &mut time, "Draw track");
    assert!(app.road_tool.is_some() && app.transit.drawing_track);
    app.road_action(RoadAction::Lay(vec![
        Vec3::new(-600.0, 0.0, 0.0),
        Vec3::new(600.0, 0.0, 0.0),
    ]));
    assert!(app.road_tool.is_some(), "still drawing after a leg");
    click(&mut app, &ctx, &mut time, "Done drawing the track");
    assert!(app.road_tool.is_none(), "the tool is put down");
    assert_eq!(transit::railways(&app.world).len(), 1, "what's laid stays");
    // Step 2 starts by itself, with the line selected (not the track
    // just drawn), and the status bar says what a click does now.
    app.follow_transit_steps();
    assert!(app.transit.adding);
    let line = app.edited_line().unwrap();
    assert_eq!(app.selected, Some(line));
    assert_eq!(
        app.situation(),
        Some(super::next_step::Situation::AddStops { bus: false })
    );
    let at = app.transit_bar().unwrap();
    assert_eq!(at.step, Step::Stations);

    // 2. Two stations clicked, then Done adding in the bar.
    app.add_transit_stop(Vec3::new(-300.0, 0.0, 0.0))
        .expect("a station on the track");
    app.add_transit_stop(Vec3::new(300.0, 0.0, 0.0))
        .expect("a second station");
    // A double-click there doesn't add it again, and the pointer over it
    // doesn't offer it.
    assert_eq!(app.add_transit_stop(Vec3::new(300.0, 0.0, 0.0)), None);
    assert_eq!(transit::stops_of(&app.world, line).len(), 2);
    let last = super::transit_steps::last_station(&app.world, line).unwrap();
    let over = transit::station_click(
        &app.world,
        axcenity_render::glam::DVec3::new(300.0, 0.0, 0.0),
        app.line_platform(),
    );
    assert!(matches!(over, Some(transit::StationClick::At(ref on)) if on.id == last));
    let ghost = super::transit_steps::station_ghost(
        Vec3::new(300.0, 0.0, 0.0),
        3,
        over.unwrap(),
        app.line_platform(),
        Some(last),
        None,
    );
    assert!(!ghost.fits, "not offered again: {}", ghost.words);
    let texts = click(&mut app, &ctx, &mut time, "Done adding");
    assert!(!app.transit.adding, "adding is done");
    assert!(
        texts.iter().any(|(t, _)| t.contains("Draw the track")),
        "step 1 is named: {texts:?}"
    );

    // Play puts the camera low on the first station's platform, looking
    // along the way the train leaves (not straight down from far away).
    let (eye, target) = app.watch_spot().expect("a place to watch from");
    let first = Vec3::new(-300.0, 0.0, 0.0);
    assert!(eye.y < 10.0 / 0.35, "low: {eye}");
    assert!((eye - first).length() < 40.0 / 0.35, "beside it: {eye}");
    assert!(
        (target - eye).x.abs() > (target - eye).z.abs(),
        "along the track"
    );
    // And nobody waits on the timetable: that game's clock is moved so a
    // train comes into the first station in 5 s.
    let now = 1_798_000_000.0;
    let shift = app.watch_shift(now).expect("a timetable");
    let settings = transit::LineSettings::of(&app.world, app.edited_line().unwrap()).unwrap();
    let (_, found) = app.edited_route().unwrap();
    let table =
        transit::timetable::LineTimetable::new(found.route.as_ref().unwrap(), &settings).unwrap();
    // Running in 4 s after Play (not already standing there), standing at
    // the first station by 5.5 s.
    let route = found.route.as_ref().unwrap();
    let first = route.legs[0].stops[0].stop;
    let standing_first = |clock: f64| {
        (0..table.trains).any(|k| {
            let place = table.place(table.phase(k, clock));
            place
                .standing
                .is_some_and(|i| route.legs[place.leg].stops[i].stop == first)
        })
    };
    assert!(!standing_first(now + shift + 4.0), "not there yet");
    assert!(standing_first(now + shift + 5.5), "come in");

    // 3. The bar now offers Play, and more stations.
    let at = app.transit_bar().unwrap();
    assert_eq!(at.step, Step::Run);
    frame(&mut app, &ctx, &mut time, Vec::new());
    let texts = frame(&mut app, &ctx, &mut time, Vec::new());
    for name in ["Play to watch it run", "Add more stations"] {
        assert!(
            texts.iter().any(|(t, _)| t.ends_with(name)),
            "{name} in {texts:?}"
        );
    }
    click(&mut app, &ctx, &mut time, "Add more stations");
    assert!(app.transit.adding);
    // Esc's twin: the step ends, the line stays.
    app.end_transit_step();
    assert!(!app.transit.adding);
    assert_eq!(app.edited_line(), Some(line));
}

/// A new line with a straight double track from x = 0 to `long` units,
/// adding stations.
pub(super) fn adding_on_a_track(long: f32, name: &str) -> EditorApp {
    let project = super::tests::copy_of_example("roads", name);
    let mut app = EditorApp::new(Some(&project));
    app.insert_transit_line(Mode::Metro);
    app.transit.in_properties = true;
    app.start_drawing_track();
    app.road_action(RoadAction::Finish(vec![
        Vec3::new(0.0, 0.0, 0.0),
        Vec3::new(long, 0.0, 0.0),
    ]));
    app.follow_transit_steps();
    assert!(app.transit.adding);
    app.refresh_transit_view();
    app
}

/// Paul's case (2026-12-29): the pointer 25 m from a track's buffer
/// stops, moving a little as a hand does. The ghost must say what a
/// click does there (it hid, and the click was refused without a word),
/// and the click must add the station, as near as it fits.
#[test]
fn a_click_near_a_tracks_end_adds_the_station_as_near_as_it_fits() {
    let end = 400.0 / 0.35;
    let mut app = adding_on_a_track(end, "station-near-end");
    let line = app.edited_line().unwrap();
    let mut spot = Vec3::new(end - 25.0 / 0.35, 0.0, 0.0);
    for _ in 0..12 {
        spot.x += 0.07;
        app.viewport.line_tool.point_at_track(spot);
        app.follow_station_ghost();
        let ghost = app.transit.view.as_ref().unwrap().ghost.clone();
        let ghost = ghost.expect("a ghost for the spot pointed at");
        assert_eq!(ghost.spot, spot, "the ghost is for where the pointer is");
        assert!(ghost.fits, "{}", ghost.words);
        assert!(
            ghost.words.contains("as near here as it fits"),
            "{}",
            ghost.words
        );
    }
    app.add_transit_stop(spot)
        .expect("the click adds a station");
    let stops = transit::stops_of(&app.world, line);
    assert_eq!(stops.len(), 1);
    let found = transit::line_route(&app.world, line);
    assert!(found.stops[0].on.is_some(), "at its station");
    // Its platforms end 10 m before the track's.
    let station = super::transit_steps::last_station(&app.world, line).unwrap();
    let on = axcenity_procedural::rail::station::station_on(&app.world, station).unwrap();
    assert!((on.to - (end as f64 - 10.0 / 0.35)).abs() < 1.0, "{on:?}");
}

/// A track too short for a 6-car metro's station offers shorter trains,
/// and the click takes them and adds the station: never a silent click.
#[test]
fn a_track_too_short_for_the_trains_offers_shorter_ones_in_one_click() {
    let end = 95.0 / 0.35;
    let mut app = adding_on_a_track(end, "station-short-track");
    let line = app.edited_line().unwrap();
    let spot = Vec3::new(end / 2.0, 0.0, 0.0);
    app.viewport.line_tool.point_at_track(spot);
    app.follow_station_ghost();
    let ghost = app.transit.view.as_ref().unwrap().ghost.clone().unwrap();
    assert!(ghost.words.contains("95 m long"), "{}", ghost.words);
    assert!(ghost.words.contains("-car trains"), "{}", ghost.words);
    app.add_transit_stop(spot)
        .expect("shorter trains, then the station");
    let settings = transit::LineSettings::of(&app.world, line).unwrap();
    assert!(settings.cars < 6, "{}", settings.cars);
    assert_eq!(transit::stops_of(&app.world, line).len(), 1);
}

pub(super) fn cars_of(app: &EditorApp, line: InstanceId) -> usize {
    transit::LineSettings::of(&app.world, line).unwrap().cars
}

fn platform_of(app: &EditorApp, station: InstanceId) -> f64 {
    app.world
        .get(station)
        .unwrap()
        .property("PlatformLength")
        .and_then(Value::as_number)
        .unwrap()
}

/// The layout thread's beginner job (2026-12-29): one straight 228 m
/// track, a station at a quarter and one at three quarters. The second
/// was refused "Too near Station 1" and Play couldn't be reached. Now the
/// first station fits the line's trains to the track (its length wasn't
/// picked by hand), says so, and the second goes in.
#[test]
fn a_lines_first_station_on_a_short_track_fits_its_trains_so_a_second_fits() {
    let end = 228.0 / 0.35;
    let mut app = adding_on_a_track(end, "fit-trains");
    let line = app.edited_line().unwrap();
    assert_eq!(cars_of(&app, line), 6);
    let first = Vec3::new(end * 0.25, 0.0, 0.0);
    app.viewport.line_tool.point_at_track(first);
    app.follow_station_ghost();
    let ghost = app.transit.view.as_ref().unwrap().ghost.clone().unwrap();
    assert!(ghost.fits, "{}", ghost.words);
    assert!(
        ghost.words.contains("3-car trains so two stations fit"),
        "{}",
        ghost.words
    );
    app.add_transit_stop(first).expect("the first station");
    assert_eq!(cars_of(&app, line), 3);
    assert!(
        app.toasts
            .texts()
            .iter()
            .any(|t| t.contains("Trains on this line are now 3 cars")),
        "{:?}",
        app.toasts.texts()
    );
    let second = Vec3::new(end * 0.75, 0.0, 0.0);
    app.refresh_transit_view();
    app.viewport.line_tool.point_at_track(second);
    app.follow_station_ghost();
    let ghost = app.transit.view.as_ref().unwrap().ghost.clone().unwrap();
    assert!(ghost.fits, "{}", ghost.words);
    app.add_transit_stop(second).expect("the second station");
    assert_eq!(transit::stops_of(&app.world, line).len(), 2);
    assert_eq!(app.line_stations(line).len(), 2);
    // The fit and the first station were one undo step.
    app.undo();
    app.undo();
    assert_eq!(transit::stops_of(&app.world, line).len(), 0);
    assert_eq!(cars_of(&app, line), 6, "the fit undone with its station");
}

/// A train length picked by hand stays as it is on the first station;
/// a later station too near another offers shorter trains in the same
/// click (the line's own stations shortened with them), one undo step.
#[test]
fn a_hand_picked_length_stays_and_a_station_too_near_another_offers_shorter_trains() {
    let end = 228.0 / 0.35;
    let mut app = adding_on_a_track(end, "fit-trains-by-hand");
    let line = app.edited_line().unwrap();
    app.world
        .set_property(line, "Cars", Value::Number(5.0))
        .unwrap();
    assert!(app.cars_by_hand(line));
    app.add_transit_stop(Vec3::new(end * 0.25, 0.0, 0.0))
        .expect("the first station");
    assert_eq!(cars_of(&app, line), 5, "a length picked by hand is kept");
    let first = app.line_stations(line)[0];
    let second = Vec3::new(end * 0.75, 0.0, 0.0);
    app.refresh_transit_view();
    app.viewport.line_tool.point_at_track(second);
    app.follow_station_ghost();
    let ghost = app.transit.view.as_ref().unwrap().ghost.clone().unwrap();
    assert!(ghost.fits, "{}", ghost.words);
    assert!(
        ghost.words.contains("Too near") && ghost.words.contains("-car trains"),
        "{}",
        ghost.words
    );
    app.history.seal();
    app.add_transit_stop(second)
        .expect("shorter trains, then the station");
    let cars = cars_of(&app, line);
    assert!(cars < 5, "{cars}");
    assert_eq!(app.line_stations(line).len(), 2);
    let long = axcenity_procedural::rail::station::platform_for(cars);
    assert!(
        (platform_of(&app, first) - long).abs() < 1e-6,
        "Station 1 shortened too"
    );
    app.undo();
    assert_eq!(cars_of(&app, line), 5, "one undo step");
    assert_eq!(app.line_stations(line).len(), 1);
}

/// The layout thread's two-tracks job (2026-12-29): a station click on
/// open ground did nothing and said nothing. It says where to click.
#[test]
fn a_station_click_off_the_track_says_to_click_on_a_track() {
    let end = 400.0 / 0.35;
    let mut app = adding_on_a_track(end, "station-off-track");
    let line = app.edited_line().unwrap();
    assert!(
        app.add_transit_stop(Vec3::new(end / 2.0, 0.0, 300.0))
            .is_none()
    );
    assert!(transit::stops_of(&app.world, line).is_empty());
    assert!(
        app.toasts
            .texts()
            .iter()
            .any(|t| t.contains("Click on a track to add a station")),
        "{:?}",
        app.toasts.texts()
    );
}

/// Ride it puts the rider on the first platform looking across at the
/// track, so the train coming in is in sight (the camera looked the same
/// way on every line, and a rider faced the fence, 2026-12-30).
#[test]
fn ride_it_stands_the_rider_on_the_platform_facing_the_track() {
    let end = 1600.0 / 0.35;
    let mut app = adding_on_a_track(end, "ride-facing");
    app.add_transit_stop(Vec3::new(end * 0.2, 0.0, 0.0))
        .expect("station 1");
    app.add_transit_stop(Vec3::new(end * 0.8, 0.0, 0.0))
        .expect("station 2");
    app.refresh_transit_view();
    let (spot, look) = app.ride_spot().expect("a place to stand");
    let (at, way, _) = app.first_platform().expect("a first stop");
    // The track runs along x: the spot is 4.5 m off the train's own
    // track to one side, looking straight back across at it.
    let across = spot.z - at.z as f32;
    assert!((across.abs() - 4.5 / 0.35).abs() < 0.1, "{spot} {at}");
    assert!(way.x.abs() > 0.99, "{way}");
    assert!(
        look.z * across < 0.0 && look.x.abs() < 0.01,
        "{spot} {look}"
    );
    assert!((look.length() - 1.0).abs() < 1e-3);
}
