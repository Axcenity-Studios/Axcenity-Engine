//! Finishing a route between two road ends (`app/road_route.rs`, Paul
//! 2026-12-30: "autocompletion to find the shortest possible path to
//! finish the route").

use std::f32::consts::PI;

use axcenity_procedural::PathPreset;
use axcenity_render::glam::{Vec2, Vec3};

use super::road_route::{Piece, points_along, shortest_way};
use super::roads_tests::ground_at;
use super::*;
use crate::viewport::SplineAction;
use crate::viewport::road::Blocked;

/// Where `pieces` end, and heading which way, from `from` heading `way`.
fn ends_at(from: Vec2, way: Vec2, pieces: &[Piece], radius: f32) -> (Vec2, f32) {
    let points = points_along(from, way, pieces, radius, f32::INFINITY);
    let mut heading = way.y.atan2(way.x);
    for piece in pieces {
        match *piece {
            Piece::Left(a) => heading += a,
            Piece::Right(a) => heading -= a,
            Piece::Straight(_) => {}
        }
    }
    (points.last().unwrap().at, heading)
}

#[test]
fn the_shortest_way_leaves_and_arrives_the_ways_asked_round_its_radius() {
    let radius = 12.0;
    let cases: [(Vec2, f32, Vec2, f32); 5] = [
        (Vec2::ZERO, 0.0, Vec2::new(100.0, 0.0), 0.0),
        (Vec2::ZERO, 0.0, Vec2::new(60.0, 40.0), PI / 2.0),
        (Vec2::ZERO, 0.0, Vec2::new(-30.0, 10.0), PI),
        (Vec2::new(5.0, -7.0), 1.0, Vec2::new(10.0, 3.0), -2.5),
        (Vec2::ZERO, 0.0, Vec2::new(8.0, 20.0), 0.3),
    ];
    for (from, a, to, b) in cases {
        let way = Vec2::new(a.cos(), a.sin());
        let to_way = Vec2::new(b.cos(), b.sin());
        let pieces = shortest_way(from, way, to, to_way, radius).expect("a way");
        let (end, heading) = ends_at(from, way, &pieces, radius);
        assert!(
            end.distance(to) < 0.05,
            "{from} {a} -> {to} {b}: ends at {end}"
        );
        let off = (heading - b).rem_euclid(2.0 * PI);
        assert!(
            !(1e-3..=2.0 * PI - 1e-3).contains(&off),
            "heading {heading} not {b}"
        );
    }
    // Straight on, it's one straight.
    let pieces = shortest_way(Vec2::ZERO, Vec2::X, Vec2::new(50.0, 0.0), Vec2::X, radius).unwrap();
    let points = points_along(Vec2::ZERO, Vec2::X, &pieces, radius, f32::INFINITY);
    assert_eq!(points.len(), 2, "{points:?}");
    assert!(points[0].straight);
    assert!(points[1].at.distance(Vec2::new(50.0, 0.0)) < 1e-3);
}

#[test]
fn a_routes_bends_get_a_point_each_thirty_degrees_and_the_curve_through_them_keeps_round() {
    use axcenity_core::Vector3;
    use axcenity_core::spline::{ControlPoint, SplineCurve};
    let curve_of = |points: &[super::road_route::RoutePoint]| {
        let controls: Vec<ControlPoint> = points
            .iter()
            .map(|p| ControlPoint {
                straight: p.straight,
                smoothing: p.smoothing,
                ..ControlPoint::at(Vector3::new(p.at.x, 0.0, p.at.y))
            })
            .collect();
        let line: Vec<Vec3> = SplineCurve::new(&controls, false)
            .unwrap()
            .polyline(0.5)
            .into_iter()
            .map(|v| Vec3::new(v.x, v.y, v.z))
            .collect();
        axcenity_procedural::road_shape::tightest_bend(&line)
    };
    // A right angle between two straights: its two ends, the straights'
    // ends, and two between round the bend.
    let radius = 30.0;
    let pieces = [
        Piece::Straight(140.0),
        Piece::Left(PI / 2.0),
        Piece::Straight(140.0),
    ];
    let points = points_along(Vec2::ZERO, Vec2::X, &pieces, radius, f32::INFINITY);
    assert_eq!(points.len(), 6, "{points:?}");
    let tightest = curve_of(&points);
    assert!(
        tightest >= radius * 0.9,
        "bends round {tightest}, not {radius}"
    );
    // A track's gentle S: a point at each bend's ends and nothing else.
    let radius = 1500.0;
    let pieces = [
        Piece::Straight(100.0),
        Piece::Left(0.09),
        Piece::Straight(140.0),
        Piece::Right(0.09),
        Piece::Straight(100.0),
    ];
    let points = points_along(Vec2::ZERO, Vec2::X, &pieces, radius, f32::INFINITY);
    assert_eq!(points.len(), 6, "{points:?}");
    let tightest = curve_of(&points);
    assert!(
        tightest >= radius * 0.9,
        "bends round {tightest}, not {radius}"
    );
}

/// Flat ground 400 across round the origin.
fn flat_ground() -> (EditorApp, InstanceId) {
    let mut app = EditorApp::new(None);
    let terrain = super::road_edit_buttons_tests::ground(&mut app);
    (app, terrain)
}

/// A road of `preset` from `from` to `to` (X, Z) on the land.
fn road(
    app: &mut EditorApp,
    terrain: InstanceId,
    preset: PathPreset,
    from: Vec2,
    to: Vec2,
) -> InstanceId {
    let on = |p: Vec2| Vec3::new(p.x, ground_at(app, terrain, p.x, p.y), p.y);
    let line = [on(from), on(to)];
    let path = app.draw_road(preset, &line).expect("a road");
    app.history.seal();
    app.world.get(path).unwrap().parent().unwrap()
}

#[test]
fn two_road_ends_apart_get_a_route_shown_first_and_built_as_one_road_in_one_step() {
    let (mut app, terrain) = flat_ground();
    // Paul's picture: two ends pointing roughly at each other across open
    // ground, one well to the side of the other's line.
    let spline = road(
        &mut app,
        terrain,
        PathPreset::Street,
        Vec2::new(-150.0, 0.0),
        Vec2::new(-60.0, 0.0),
    );
    let other = road(
        &mut app,
        terrain,
        PathPreset::Street,
        Vec2::new(40.0, 140.0),
        Vec2::new(40.0, 60.0),
    );
    app.finish_roads();
    let path = super::roads::road_of(&app.world, spline).unwrap();
    app.select_from_viewport(Some(path));
    let view = app.route_view().expect("offered");
    assert_eq!(view.name, app.world.get(other).unwrap().name());
    assert!(view.outline.is_none());

    app.spline_action(SplineAction::FinishRoute);
    let view = app.route_view().expect("shown");
    let outline = view.outline.expect("its strip");
    assert_eq!(outline.blocked, None, "it can be built");
    let points_before = crate::splines::points(&app.world, spline).len();
    assert_eq!(points_before, 2, "nothing built yet");

    let steps = app.history.undo_labels().len();
    app.spline_action(SplineAction::BuildRoute);
    app.finish_roads();
    assert!(app.world.get(other).is_none(), "one road now");
    let points = crate::splines::points(&app.world, spline);
    // Its two ends' roads' points, and as few between as its shape
    // needs: out of the end, round a bend of 22° (one) and one of 68°
    // (three), into the other end.
    assert!(points.len() <= 3 + 7, "few points: {}", points.len());
    assert_eq!(app.history.undo_labels().len(), steps + 1);
    assert_eq!(app.history.undo_label(), Some("Finish the route"));
    let line = axcenity_procedural::paths::road_line(&app.world, path, 1.0).unwrap();
    let settings =
        axcenity_procedural::paths::PathSettings::of(app.world.get(path).unwrap()).unwrap();
    let least = settings.span() + axcenity_procedural::road_shape::BEND_MARGIN;
    let tightest = axcenity_procedural::road_shape::tightest_bend(&line);
    assert!(
        tightest >= least,
        "bends round {tightest}, the least is {least}"
    );
    // It goes where the other road was.
    assert!(
        line.iter()
            .any(|p| Vec2::new(p.x, p.z).distance(Vec2::new(40.0, 140.0)) < 1.0)
    );

    app.undo();
    app.finish_roads();
    assert!(app.world.get(other).is_some(), "undo makes them two again");
    assert_eq!(crate::splines::points(&app.world, spline).len(), 2);
}

/// The town block walk (2026-12-30): "Finish the route to …" stood over
/// the whole town, as every street had another's end within 500 m. It's
/// offered now only for a loose end near another's, each pointing at the
/// other.
#[test]
fn the_route_is_offered_only_between_loose_ends_near_and_facing_each_other() {
    let offered = |app: &mut EditorApp, spline: InstanceId| {
        app.finish_roads();
        let path = super::roads::road_of(&app.world, spline).unwrap();
        app.select_from_viewport(Some(path));
        app.route_offer().is_some()
    };
    let street = |app: &mut EditorApp, terrain, from: (f32, f32), to: (f32, f32)| {
        road(
            app,
            terrain,
            PathPreset::Street,
            Vec2::new(from.0, from.1),
            Vec2::new(to.0, to.1),
        )
    };
    // Facing, but over 100 m apart.
    let (mut app, terrain) = flat_ground();
    let spline = street(&mut app, terrain, (-190.0, 0.0), (-160.0, 0.0));
    street(&mut app, terrain, (190.0, 0.0), (160.0, 0.0));
    assert!(!offered(&mut app, spline), "too far");
    // Near, but side by side: a route would turn back.
    let (mut app, terrain) = flat_ground();
    let spline = street(&mut app, terrain, (-150.0, 0.0), (-60.0, 0.0));
    street(&mut app, terrain, (-150.0, 60.0), (-60.0, 60.0));
    assert!(!offered(&mut app, spline), "not facing");
    // Near and facing, but the end is on a street already: a T, not a
    // loose end.
    let (mut app, terrain) = flat_ground();
    street(&mut app, terrain, (-150.0, 0.0), (150.0, 0.0));
    let spline = street(&mut app, terrain, (0.0, -150.0), (0.0, 0.0));
    street(&mut app, terrain, (0.0, 150.0), (0.0, 60.0));
    assert!(!offered(&mut app, spline), "its end meets a street");
    // Loose, near and facing: offered.
    let (mut app, terrain) = flat_ground();
    let spline = street(&mut app, terrain, (0.0, -150.0), (0.0, -20.0));
    // (Off to the side: straight on, they'd be joined instead.)
    street(&mut app, terrain, (80.0, 150.0), (80.0, 60.0));
    assert!(offered(&mut app, spline));
}

#[test]
fn cancelling_a_route_shown_builds_nothing() {
    let (mut app, terrain) = flat_ground();
    let spline = road(
        &mut app,
        terrain,
        PathPreset::Street,
        Vec2::new(-150.0, 0.0),
        Vec2::new(-60.0, 0.0),
    );
    road(
        &mut app,
        terrain,
        PathPreset::Street,
        Vec2::new(40.0, 140.0),
        Vec2::new(40.0, 60.0),
    );
    app.finish_roads();
    let path = super::roads::road_of(&app.world, spline).unwrap();
    app.select_from_viewport(Some(path));
    app.spline_action(SplineAction::FinishRoute);
    assert!(app.route_view().unwrap().outline.is_some());
    let steps = app.history.undo_labels().len();
    app.spline_action(SplineAction::CancelRoute);
    assert!(app.route_view().unwrap().outline.is_none(), "offered again");
    assert_eq!(app.history.undo_labels().len(), steps);
    assert_eq!(crate::splines::points(&app.world, spline).len(), 2);
}

#[test]
fn a_tracks_route_bends_no_tighter_than_its_line_speed_takes() {
    let (mut app, _) = flat_ground();
    let on = |x: f32, z: f32| Vec3::new(x, 5.0, z);
    let path = app
        .draw_road(PathPreset::Railway, &[on(-100.0, 0.0), on(0.0, 0.0)])
        .expect("a track");
    let settings =
        axcenity_procedural::paths::PathSettings::of(app.world.get(path).unwrap()).unwrap();
    let least =
        (axcenity_procedural::rail::tightest_radius(f64::from(settings.line_speed)) / 0.35) as f32;
    assert!(super::road_route::least_radius(&settings) >= least);
    assert!(
        least > settings.span() * 4.0,
        "a track's is its speed's, not its width's"
    );
}

#[test]
fn a_route_too_steep_for_its_road_is_shown_red_with_why_and_not_built() {
    let (mut app, terrain) = super::roads_tests::sloped_ground();
    // Up the slope (0.1 a unit along X), 20 high over 200: steeper than
    // a highway takes (0.06).
    let spline = road(
        &mut app,
        terrain,
        PathPreset::Highway,
        Vec2::new(-120.0, -40.0),
        Vec2::new(-100.0, 0.0),
    );
    let other = road(
        &mut app,
        terrain,
        PathPreset::Highway,
        Vec2::new(120.0, 40.0),
        Vec2::new(100.0, 0.0),
    );
    app.finish_roads();
    let path = super::roads::road_of(&app.world, spline).unwrap();
    app.select_from_viewport(Some(path));
    app.spline_action(SplineAction::FinishRoute);
    let outline = app.route_view().and_then(|v| v.outline).expect("shown");
    let why = outline.blocked.expect("too steep");
    assert!(matches!(why, Blocked::Steep { .. }), "{why:?}");
    assert!(!why.text().is_empty());
    // 20 up between ends a short way apart: no shaping helps, and it says so.
    let shape = app.route_view().unwrap().shape.expect("asked");
    assert!(shape.is_err(), "{shape:?}");
    let steps = app.history.undo_labels().len();
    app.spline_action(SplineAction::BuildRoute);
    assert_eq!(app.history.undo_labels().len(), steps, "nothing built");
    assert!(app.world.get(other).is_some());
}

/// Flat ground 3000 across round the origin, for tracks' wide curves.
fn wide_ground() -> EditorApp {
    let mut app = EditorApp::new(None);
    let workspace = app.world.workspace();
    let terrain = app.world.create(ClassName::Terrain).unwrap();
    app.world.set_parent(terrain, Some(workspace)).unwrap();
    for (name, value) in [
        ("Position", Value::Vector3(Vector3::default())),
        ("Size", Value::Vector3(Vector3::new(3000.0, 100.0, 3000.0))),
    ] {
        app.world.set_property(terrain, name, value).unwrap();
    }
    let data = axcenity_core::TerrainData::flat(301, 301, 0.05).unwrap();
    app.world.set_terrain(terrain, std::sync::Arc::new(data));
    app
}

/// A track of `preset` laid for `speed` km/h from `from` to `to`.
fn track(app: &mut EditorApp, preset: PathPreset, speed: f32, from: Vec2, to: Vec2) -> InstanceId {
    let on = |p: Vec2| Vec3::new(p.x, 5.0, p.y);
    let path = app.draw_road(preset, &[on(from), on(to)]).expect("a track");
    app.world
        .set_property(path, "LineSpeed", Value::Number(f64::from(speed)))
        .unwrap();
    app.history.seal();
    app.world.get(path).unwrap().parent().unwrap()
}

/// Finishes the route from the selected `spline`'s road and gives its
/// card's view.
fn shown(app: &mut EditorApp, spline: InstanceId) -> crate::viewport::RouteView {
    app.finish_roads();
    let path = super::roads::road_of(&app.world, spline).unwrap();
    app.select_from_viewport(Some(path));
    assert!(app.route_view().is_some(), "offered");
    app.spline_action(SplineAction::FinishRoute);
    app.route_view()
        .filter(|v| v.outline.is_some())
        .expect("shown")
}

#[test]
fn a_railways_route_with_room_keeps_to_its_line_speeds_curves_and_builds() {
    let mut app = wide_ground();
    // Two tracks end to end, 700 apart and 30 to the side: a gentle S.
    let spline = track(
        &mut app,
        PathPreset::Railway,
        100.0,
        Vec2::new(-900.0, 0.0),
        Vec2::new(-350.0, 0.0),
    );
    let other = track(
        &mut app,
        PathPreset::Railway,
        100.0,
        Vec2::new(900.0, 30.0),
        Vec2::new(350.0, 30.0),
    );
    let view = shown(&mut app, spline);
    let outline = view.outline.unwrap();
    assert_eq!(outline.blocked, None);
    assert_eq!(view.slower, None, "laid for its own 100 km/h");
    let least = (axcenity_procedural::rail::tightest_radius(100.0) / 0.35) as f32;
    let tightest = axcenity_procedural::road_shape::tightest_bend(&outline.line);
    assert!(
        tightest >= least * 0.95,
        "bends round {tightest}, 100 km/h takes {least}"
    );
    app.spline_action(SplineAction::BuildRoute);
    app.finish_roads();
    assert!(app.world.get(other).is_none(), "one track now");
    // A gentle S: a point at each bend's ends, one out of each end.
    let points = crate::splines::points(&app.world, spline);
    assert!(points.len() <= 3 + 6, "few points: {}", points.len());
}

#[test]
fn a_metro_route_without_room_for_its_speeds_curves_slows_its_trains_and_says_so() {
    let mut app = wide_ground();
    // A right angle 300 out each way: no room for 90 km/h's curve.
    let spline = track(
        &mut app,
        PathPreset::DoubleTrack,
        90.0,
        Vec2::new(-700.0, 0.0),
        Vec2::new(-300.0, 0.0),
    );
    track(
        &mut app,
        PathPreset::DoubleTrack,
        90.0,
        Vec2::new(0.0, 700.0),
        Vec2::new(0.0, 300.0),
    );
    let view = shown(&mut app, spline);
    let outline = view.outline.unwrap();
    assert_eq!(outline.blocked, None, "it fits slower");
    let speed = view.slower.expect("slower than 90 km/h");
    assert!((25.0..90.0).contains(&speed), "{speed}");
    let least = (axcenity_procedural::rail::tightest_radius(f64::from(speed)) / 0.35) as f32;
    let tightest = axcenity_procedural::road_shape::tightest_bend(&outline.line);
    assert!(
        tightest >= least * 0.95,
        "bends round {tightest}, {speed} km/h takes {least}"
    );
    // Not a loop round: about as short as the corner allows (the line is
    // both tracks' and the route's).
    let length: f32 = outline.line.windows(2).map(|w| w[0].distance(w[1])).sum();
    assert!(length - 800.0 < 1.2 * 600.0, "{length}");
    app.spline_action(SplineAction::BuildRoute);
    app.finish_roads();
    let points = crate::splines::points(&app.world, spline);
    assert!(points.len() <= 3 + 8, "few points: {}", points.len());
}

#[test]
fn a_track_route_too_steep_for_trains_is_red_with_why() {
    let (mut app, terrain) = super::roads_tests::sloped_ground();
    // 0.1 a unit along X: four times what a railway climbs.
    let spline = road(
        &mut app,
        terrain,
        PathPreset::Siding,
        Vec2::new(-120.0, -40.0),
        Vec2::new(-100.0, 0.0),
    );
    road(
        &mut app,
        terrain,
        PathPreset::Siding,
        Vec2::new(120.0, 40.0),
        Vec2::new(100.0, 0.0),
    );
    let view = shown(&mut app, spline);
    let why = view.outline.unwrap().blocked.expect("too steep");
    assert!(matches!(why, Blocked::Steep { .. }), "{why:?}");
}

/// Flat ground 400 across with a ridge 15 high across the middle (X -30
/// to 30), its sides 50% steep.
fn ridge_ground() -> (EditorApp, InstanceId) {
    let (mut app, terrain) = flat_ground();
    raise_ridge(&mut app, terrain);
    (app, terrain)
}

/// A ridge 15 high on `terrain` (flat, 400 across, 2 units a sample)
/// across its middle, X -30 to 30: its sides 50% steep.
pub(super) fn raise_ridge(app: &mut EditorApp, terrain: InstanceId) {
    let mut data = (**app.world.terrain(terrain).unwrap()).clone();
    let all = data.bounds();
    let heights = data.heights_mut_in(all);
    for z in 0..201 {
        for x in 0..201 {
            let wx = x as f32 * 2.0 - 200.0;
            let rise = (1.0 - (wx.abs() / 30.0)).max(0.0) * 15.0;
            heights[z * 201 + x] = 0.05 + rise / 100.0;
        }
    }
    app.world.set_terrain(terrain, std::sync::Arc::new(data));
}

#[test]
fn a_route_too_steep_offers_ground_shaped_to_fit_says_how_deep_and_builds_it_in_one_step() {
    let (mut app, terrain) = ridge_ground();
    // Two streets end on, the ridge between: straight over it climbs 50%.
    let spline = road(
        &mut app,
        terrain,
        PathPreset::Street,
        Vec2::new(-160.0, 0.0),
        Vec2::new(-70.0, 0.0),
    );
    let other = road(
        &mut app,
        terrain,
        PathPreset::Street,
        Vec2::new(160.0, 0.0),
        Vec2::new(70.0, 0.0),
    );
    let view = shown(&mut app, spline);
    assert!(matches!(
        view.outline.as_ref().unwrap().blocked,
        Some(Blocked::Steep { .. })
    ));
    let shape = view.shape.expect("offered").expect("it can be shaped");
    assert!(!shape.shaped);
    assert!(!shape.cut.is_empty() && !shape.bank.is_empty(), "{shape:?}");

    let heights = |app: &EditorApp| app.world.terrain(terrain).unwrap().heights().to_vec();
    let ground_before = heights(&app);
    app.spline_action(SplineAction::ShapeRouteGround);
    let view = app.route_view().expect("shown");
    assert!(view.shape.as_ref().unwrap().as_ref().unwrap().shaped);
    assert_eq!(
        view.outline.unwrap().blocked,
        None,
        "it fits on the ground shaped"
    );
    assert!(heights(&app) == ground_before, "only shown so far");

    let steps = app.history.undo_labels().len();
    app.spline_action(SplineAction::BuildRoute);
    app.finish_roads();
    assert!(app.world.get(other).is_none(), "one road now");
    assert_eq!(app.history.undo_labels().len(), steps + 1, "one step");
    assert!(heights(&app) != ground_before, "the ground was shaped");
    let path = super::roads::road_of(&app.world, spline).unwrap();
    let line = axcenity_procedural::paths::road_line(&app.world, path, 1.0).unwrap();
    let steepest = line
        .windows(9)
        .map(|w| {
            let run = Vec2::new(w[8].x - w[0].x, w[8].z - w[0].z).length();
            (w[8].y - w[0].y).abs() / run.max(1e-3)
        })
        .fold(0.0, f32::max);
    assert!(steepest <= 0.12 + 0.01, "climbs {steepest}");

    app.undo();
    app.finish_roads();
    assert!(heights(&app) == ground_before, "undo puts the ground back");
    assert!(app.world.get(other).is_some());
}

#[test]
fn a_leg_drawn_too_steep_offers_ground_shaped_to_fit_and_lays_it_with_the_road() {
    use crate::viewport::road::{Blocked, RoadAction};
    let (mut app, terrain) = ridge_ground();
    let heights = |app: &EditorApp| app.world.terrain(terrain).unwrap().heights().to_vec();
    let before = heights(&app);
    app.toggle_road_tool(PathPreset::Street);
    // From the flat up the ridge's side to its top: 15 up over 80, 19%.
    let a = Vec3::new(
        -80.0,
        super::roads_tests::ground_at(&app, terrain, -80.0, 0.0),
        0.0,
    );
    let b = Vec3::new(
        0.0,
        super::roads_tests::ground_at(&app, terrain, 0.0, 0.0),
        0.0,
    );
    app.viewport.road_tool.points = vec![a];
    app.viewport.road_tool.hover = Some(b);
    app.viewport.road_tool.blocked = Some(Blocked::Steep {
        slope: 0.19,
        most: 0.12,
    });
    app.update_leg_shaping();
    let shape = app
        .leg_shaping
        .offered()
        .cloned()
        .expect("ground offered for the leg");
    assert!(shape.words.contains("cuts up to"), "{}", shape.words);
    // Its far end goes down into the cut: no steeper than a street climbs.
    assert!(shape.end_y < b.y - 1.0, "{} vs {}", shape.end_y, b.y);
    assert!((shape.end_y - a.y) / 80.0 <= 0.12 + 1e-3);
    // Nothing changes till the click lays it.
    assert_eq!(heights(&app), before);
    app.viewport.road_tool.shapes = Some(shape.clone());
    let at = Vec3::new(b.x, shape.end_y, b.z);
    let steps = app.history.undo_labels().len();
    app.road_action(RoadAction::Lay(vec![a, at]));
    app.finish_roads();
    assert_eq!(app.history.undo_labels().len(), steps + 1, "one step");
    assert_ne!(heights(&app), before, "the ground is shaped");
    let path = app.laying_road.expect("a road");
    let line = axcenity_procedural::paths::road_line(&app.world, path, 2.0).unwrap();
    let steepest = line
        .windows(9)
        .map(|w| ((w[8].y - w[0].y) / Vec2::new(w[8].x - w[0].x, w[8].z - w[0].z).length()).abs())
        .fold(0.0, f32::max);
    assert!(steepest <= 0.12 + 0.01, "climbs {steepest}");
    app.undo();
    assert_eq!(heights(&app), before, "undo puts the ground back");
}
