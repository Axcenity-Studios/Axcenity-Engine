//! What the beginner path stopped on (2026-12-30): a short track takes
//! one station but the panel said "click the track again"; trains fitted
//! short stayed short once the track was longer; a refused click's warning
//! stayed on screen through Play.

use axcenity_procedural::transit;
use axcenity_render::glam::Vec3;

use super::transit_pill_tests::{adding_on_a_track, cars_of};
use super::transit_train_card_tests::card_texts_of;
use super::*;
use crate::viewport::road::RoadAction;

/// The Transit panel's steps, as text.
fn steps_texts(app: &mut EditorApp) -> Vec<String> {
    card_texts_of(app, |app, ui| {
        let line = app.edited_line();
        app.transit_steps(ui, line);
    })
}

/// The walk's track: 63 m, straight. Its first station fits 1-car trains,
/// and then there is no room for a second: the card says to draw more
/// track, with the button, instead of "Click the track again…".
#[test]
fn a_short_track_with_one_station_says_to_draw_more_track_for_the_next() {
    let end = 63.0 / 0.35;
    let mut app = adding_on_a_track(end, "room-next-station");
    let line = app.edited_line().unwrap();
    assert!(!app.no_room_for_next_station(), "room for the first");
    app.add_transit_stop(Vec3::new(end / 2.0, 0.0, 0.0))
        .expect("the first station");
    assert_eq!(cars_of(&app, line), 1, "fitted to the short track");
    assert!(app.no_room_for_next_station());
    let texts = steps_texts(&mut app);
    assert!(
        texts
            .iter()
            .any(|t| t.contains("The track has no room for station 2")),
        "{texts:?}"
    );
    assert!(
        texts.iter().any(|t| t.contains("Draw more track")),
        "{texts:?}"
    );
    assert!(
        !texts.iter().any(|t| t.contains("Click the track again")),
        "{texts:?}"
    );
    // A click there anyway is refused, and its note goes on its own.
    assert!(
        app.add_transit_stop(Vec3::new(end * 0.8, 0.0, 0.0))
            .is_none()
    );
    let refused = |app: &EditorApp| {
        app.toasts
            .texts()
            .iter()
            .filter(|t| t.contains("would overlap"))
            .count()
    };
    assert_eq!(refused(&app), 1, "{:?}", app.toasts.texts());
    let _ = app.add_transit_stop(Vec3::new(end * 0.8, 0.0, 0.0));
    assert_eq!(refused(&app), 1, "not stacked: {:?}", app.toasts.texts());
}

/// Once the track under trains the panel fitted short is longer, the
/// panel offers their length back in one click (never changing them
/// unasked), its station slid along only as far as it needs: one undo.
#[test]
fn a_longer_track_offers_the_fitted_trains_their_length_back_in_one_click() {
    let end = 63.0 / 0.35;
    let mut app = adding_on_a_track(end, "longer-trains-back");
    let line = app.edited_line().unwrap();
    app.add_transit_stop(Vec3::new(end / 2.0, 0.0, 0.0))
        .expect("the first station");
    assert_eq!(cars_of(&app, line), 1);
    assert_eq!(app.longer_trains_fit(line), None, "no room yet");

    // Draw more track: on from the end, 300 m further.
    app.transit.adding = false;
    app.start_drawing_track();
    let start = app.viewport.road_tool.points.clone();
    assert_eq!(start.len(), 1, "{start:?}");
    let further = start[0] + Vec3::new(300.0 / 0.35, 0.0, 0.0);
    app.road_action(RoadAction::Lay(vec![start[0], further]));
    app.road_action(RoadAction::Finish(vec![start[0], further]));
    app.follow_transit_steps();
    app.history.seal();
    assert_eq!(cars_of(&app, line), 1, "not changed unasked");

    let station = app.line_stations(line)[0];
    let on = axcenity_procedural::rail::station::station_on(&app.world, station);
    let railways: Vec<_> = transit::railways(&app.world)
        .iter()
        .map(|(id, piece, _)| (*id, piece.line.len()))
        .collect();
    let (cars, at) = app.longer_trains_fit(line).unwrap_or_else(|| {
        panic!(
            "longer trains fit now: {on:?} {railways:?} cars {} by hand {} fitted {:?}",
            cars_of(&app, line),
            app.cars_by_hand(line),
            app.world.get(line).unwrap().attribute("FittedCars")
        )
    });
    assert_eq!(cars, 6, "a new metro line's length");
    let texts = steps_texts(&mut app);
    assert!(
        texts
            .iter()
            .any(|t| t.contains("This line's stations have room for 6-car trains.")),
        "{texts:?}"
    );
    assert!(texts.iter().any(|t| t == "Use 6-car trains"), "{texts:?}");

    app.use_longer_trains(line, cars, &at);
    assert_eq!(cars_of(&app, line), 6);
    let on = axcenity_procedural::rail::station::station_on(&app.world, station).unwrap();
    let long = axcenity_procedural::rail::station::platform_for(6);
    assert!((on.to - on.from - long).abs() < 1.0, "{on:?}");
    assert!(on.from >= 10.0 / 0.35 - 0.01, "clear of the start: {on:?}");
    assert_eq!(app.longer_trains_fit(line), None, "offered no more");
    let found = transit::line_route(&app.world, line);
    assert!(found.stops[0].on.is_some(), "its stop moved with it");
    app.undo();
    assert_eq!(cars_of(&app, line), 1, "one undo step");
}

/// A length picked by hand is never offered back.
#[test]
fn a_hand_picked_train_length_is_never_offered_longer() {
    let end = 400.0 / 0.35;
    let mut app = adding_on_a_track(end, "longer-by-hand");
    let line = app.edited_line().unwrap();
    app.world
        .set_property(line, "Cars", axcenity_core::Value::Number(2.0))
        .unwrap();
    app.add_transit_stop(Vec3::new(end / 4.0, 0.0, 0.0))
        .expect("the first station");
    assert_eq!(cars_of(&app, line), 2);
    assert_eq!(app.longer_trains_fit(line), None);
}

/// The metro walk (2026-12-30): the part sample's land never fits two
/// stations of a 6-car metro, and nothing said so until the track ran
/// out. Step 1 now says it early, as one answer: the longest trains that
/// fit two stations there, which the first station then takes (no "Use
/// N-car trains" question with it), and Make the land bigger for more.
#[test]
fn step_one_says_early_how_long_the_trains_can_be_on_short_land() {
    let project = super::tests::copy_of_example("part", "land-said-early");
    let mut app = EditorApp::new(Some(&project));
    app.insert_transit_line(transit::Mode::Metro);
    app.transit.in_properties = true;
    let room = super::transit_land::biggest_land(&app.world)
        .unwrap()
        .room();
    let cars = (1..6)
        .rev()
        .find(|&c| super::transit_land::stations_need(2, c) <= room)
        .expect("some trains fit");
    let texts = steps_texts(&mut app);
    assert!(
        texts
            .iter()
            .any(|t| t.contains("Click on the ground where it starts")),
        "{texts:?}"
    );
    let said = format!("room for two stations of {cars}-car trains at most");
    assert!(texts.iter().any(|t| t.contains(&said)), "{said}: {texts:?}");
    assert!(
        texts.iter().any(|t| t.contains("Make the land bigger")),
        "{texts:?}"
    );
    assert!(
        !texts.iter().any(|t| t.starts_with("Use ")),
        "one answer, not a question: {texts:?}"
    );
}

/// The route line jumped from one track to the other between two
/// stations, which looked like a mistake. It's where a train crosses over
/// to turn back, and the view now marks it as that: past the station it
/// turned back at, before the next one's platforms.
#[test]
fn the_turn_back_crossover_is_marked_on_the_route_line() {
    let (mut app, line) = super::transit_train_card_tests::running_line("crossover-mark");
    app.select_from_viewport(Some(line));
    app.transit.adding = false;
    app.refresh_transit_view();
    let view = app.transit.view.as_ref().expect("the line's view");
    assert!(!view.crossovers.is_empty(), "a turn-back line crosses over");
    let stations: Vec<f32> = view.stops.iter().map(|s| s.at.x).collect();
    let (low, high) = (
        stations.iter().copied().fold(f32::MAX, f32::min),
        stations.iter().copied().fold(f32::MIN, f32::max),
    );
    for crossover in &view.crossovers {
        let middle = crate::viewport::line_tool::crossover_middle(crossover).unwrap();
        assert!(
            middle.x > low && middle.x < high,
            "between the stations: {middle:?} {stations:?}"
        );
        let sideways = crossover.first().unwrap().z - crossover.last().unwrap().z;
        assert!(
            sideways.abs() > 1.0,
            "from one track to the other: {crossover:?}"
        );
    }
}

/// With one station, a longer length is offered only if a second station
/// still fits (as the first station's fit asks): on
/// the beginner walk's 126 m track none is, and on 253 m it's 4 cars, not
/// a new line's 6, which would leave no room for station 2.
#[test]
fn longer_trains_offered_for_one_station_still_leave_room_for_a_second() {
    let end = 63.0 / 0.35;
    let mut app = adding_on_a_track(end, "longer-leaves-room");
    let line = app.edited_line().unwrap();
    app.add_transit_stop(Vec3::new(end / 3.0, 0.0, 0.0))
        .expect("the first station");
    assert_eq!(cars_of(&app, line), 1);
    let extend = |app: &mut EditorApp, metres: f32| {
        app.transit.adding = false;
        app.start_drawing_track();
        let start = app.viewport.road_tool.points.clone();
        let further = start[0] + Vec3::new(metres / 0.35, 0.0, 0.0);
        app.road_action(RoadAction::Lay(vec![start[0], further]));
        app.road_action(RoadAction::Finish(vec![start[0], further]));
        app.follow_transit_steps();
        app.history.seal();
    };
    extend(&mut app, 63.0);
    assert_eq!(app.longer_trains_fit(line), None, "126 m: no room for two");
    extend(&mut app, 127.0);
    let (cars, at) = app.longer_trains_fit(line).expect("a longer length fits");
    assert_eq!(cars, 4, "the most that leaves room for station 2");
    app.use_longer_trains(line, cars, &at);
    assert!(!app.no_room_for_next_station(), "station 2 still fits");
}

/// The status bar shows the Console's newest message, and after Done
/// adding it still said "Draw Double Track: click where the track
/// starts…". Each step now says what to do in it.
#[test]
fn the_status_message_follows_the_step_youre_on() {
    let end = 400.0 / 0.35;
    let project = super::tests::copy_of_example("roads", "status-follows-step");
    let mut app = EditorApp::new(Some(&project));
    app.insert_transit_line(transit::Mode::Metro);
    app.transit.in_properties = true;
    app.start_drawing_track();
    app.follow_transit_steps();
    app.road_action(RoadAction::Finish(vec![
        Vec3::new(0.0, 0.0, 0.0),
        Vec3::new(end, 0.0, 0.0),
    ]));
    app.follow_transit_steps();
    assert!(app.transit.adding);
    let newest = |app: &EditorApp| {
        app.output
            .lines()
            .last()
            .map(|l| l.text.clone())
            .unwrap_or_default()
    };
    assert!(
        newest(&app).contains("click on the track where each station goes"),
        "{}",
        newest(&app)
    );
    app.add_transit_stop(Vec3::new(end * 0.25, 0.0, 0.0))
        .expect("station 1");
    app.add_transit_stop(Vec3::new(end * 0.75, 0.0, 0.0))
        .expect("station 2");
    app.end_transit_step();
    app.follow_transit_steps();
    assert!(
        newest(&app).contains("is ready: press Play to watch it run"),
        "{}",
        newest(&app)
    );
    let lines = app.output.lines().len();
    app.follow_transit_steps();
    assert_eq!(app.output.lines().len(), lines, "said once");
}

/// The metro walk (2026-12-30): the first station on a 172 m track
/// fitted 1-car trains, and right after Done adding the card offered 2
/// cars. The first station now takes the longest trains two stations
/// fit, so nothing longer is offered after the second.
#[test]
fn the_first_station_takes_the_longest_trains_two_stations_fit() {
    let end = 172.0 / 0.35;
    let mut app = adding_on_a_track(end, "longest-up-front");
    let line = app.edited_line().unwrap();
    app.add_transit_stop(Vec3::new(end * 0.2, 0.0, 0.0))
        .expect("the first station");
    let longest = (1..6)
        .rev()
        .find(|&c| super::transit_land::stations_need(2, c) <= 172.0)
        .unwrap();
    assert!(longest >= 2, "{longest}");
    assert_eq!(cars_of(&app, line), longest);
    app.add_transit_stop(Vec3::new(end * 0.8, 0.0, 0.0))
        .expect("the second station fits");
    assert_eq!(transit::stops_of(&app.world, line).len(), 2);
    assert_eq!(app.longer_trains_fit(line), None, "no second question");
}
