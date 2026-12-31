use super::route::{self, CROSSOVER, Gap, JOIN, RailPiece, StopOn};
use super::*;
use crate::paths::PathPreset;
use axcenity_core::Vector3;

/// A straight railway from `a` to `b` (x, z units), a point every 3.5
/// units, with `tracks` tracks 11.7 units apart.
fn piece(a: (f64, f64), b: (f64, f64), tracks: usize) -> RailPiece {
    let (a, b) = (DVec3::new(a.0, 0.0, a.1), DVec3::new(b.0, 0.0, b.1));
    let n = (a.distance(b) / 3.5).ceil() as usize;
    let line = (0..=n).map(|k| a.lerp(b, k as f64 / n as f64)).collect();
    let spacing = 4.1 / 0.35;
    let middles = (0..tracks)
        .map(|k| (k as f64 - (tracks as f64 - 1.0) / 2.0) * spacing)
        .collect();
    RailPiece {
        line,
        middles,
        rail_top: 2.0,
        tilts: Vec::new(),
    }
}

fn at(railway: usize, along: f64) -> StopOn {
    StopOn {
        railway,
        along,
        right: true,
        ..StopOn::default()
    }
}

/// Seen from above, how far right of the way from `a` to `b` the point
/// `p` is.
fn right_of(a: DVec3, b: DVec3, p: DVec3) -> f64 {
    let way = DVec3::new(b.x - a.x, 0.0, b.z - a.z).normalize();
    let right = DVec3::new(-way.z, 0.0, way.x);
    (p - a).dot(right)
}

fn biggest_step(line: &[DVec3]) -> f64 {
    line.windows(2)
        .map(|w| w[0].distance(w[1]))
        .fold(0.0, f64::max)
}

#[test]
fn a_line_on_one_double_track_runs_out_on_one_track_and_back_on_the_other() {
    let pieces = [piece((0.0, 0.0), (1000.0, 0.0), 2)];
    let stops = [at(0, 100.0), at(0, 500.0), at(0, 900.0)];
    let route = route::build(&pieces, &stops, false).unwrap();
    assert_eq!(route.legs.len(), 2);
    assert!(!route.looped && !route.single_track);
    let (out, back) = (&route.legs[0], &route.legs[1]);
    assert_eq!(
        out.stops.iter().map(|s| s.stop).collect::<Vec<_>>(),
        [0, 1, 2]
    );
    assert_eq!(
        back.stops.iter().map(|s| s.stop).collect::<Vec<_>>(),
        [2, 1, 0]
    );
    // Stops 400 units apart, at their places along the leg.
    assert!((out.stops[1].along - 400.0).abs() < 1.0, "{:?}", out.stops);
    assert!((out.stops[2].along - 800.0).abs() < 1.0, "{:?}", out.stops);
    // Each way, the train keeps to the track on its right (once it has
    // crossed over from the track it came in on), at the rails' top.
    let spacing = 4.1 / 0.35;
    let mid_out = route::point_at(&out.line, &out.alongs, 400.0);
    let mid_back = route::point_at(&back.line, &back.alongs, 400.0);
    let (a, b) = (DVec3::ZERO, DVec3::X);
    assert!((right_of(a, b, mid_out) - spacing / 2.0).abs() < 0.01);
    assert!((right_of(a, b, mid_back) + spacing / 2.0).abs() < 0.01);
    assert!((mid_out.y - 2.0).abs() < 1e-9);
    // The back leg starts where the out leg left the train, then crosses
    // over past the platform.
    let out_end = *out.line.last().unwrap();
    assert!(back.line[0].distance(out_end) < 1e-6);
    let crossed = route::point_at(&back.line, &back.alongs, 40.0 / 0.35 + CROSSOVER);
    assert!((right_of(a, b, crossed) + spacing / 2.0).abs() < 0.01);
    // And the out leg starts where the back leg ends.
    assert!(out.line[0].distance(*back.line.last().unwrap()) < 1e-6);
    // Platforms on the railway's right: seen going out, the right doors;
    // coming back, the left.
    assert!(out.stops[1].right_doors && !out.stops[1].left_doors);
    assert!(back.stops[1].left_doors && !back.stops[1].right_doors);
    assert!(biggest_step(&out.line) < 4.0 && biggest_step(&back.line) < 4.0);
}

/// The 2026-12-29 walk: two 2-car stations 250 units apart on a double
/// track, and the drawn route wove from one track to the other between
/// them. A crossover starts past the platform's end and is done before
/// the next station's platforms.
#[test]
fn a_crossover_stays_clear_of_both_stations_platforms() {
    let pieces = [piece((0.0, 0.0), (700.0, 0.0), 2)];
    // 50 m platforms: 71 units each side of a stop's middle.
    let half = 25.0 / 0.35;
    let stop = |along| StopOn {
        half,
        ..at(0, along)
    };
    let stops = [stop(200.0), stop(450.0)];
    let route = route::build(&pieces, &stops, false).unwrap();
    let back = &route.legs[1];
    let (a, b) = (DVec3::ZERO, DVec3::X);
    let spacing = 4.1 / 0.35;
    let side = |along: f64| right_of(a, b, route::point_at(&back.line, &back.alongs, along));
    // Along the whole of the platform it stood at: the track it came in on.
    let stood = side(0.0);
    assert!((side(half) - stood).abs() < 0.01, "still on it at the platform's end");
    // Along the whole of the next station's platforms: its own track.
    let next = back.stops[1].along;
    assert!((side(next - half) + spacing / 2.0).abs() < 0.01);
    assert!((side(next) + spacing / 2.0).abs() < 0.01);
}

#[test]
fn a_line_crosses_railways_that_join_end_to_end_either_way_round() {
    // The second railway is drawn from its far end back to the join.
    let pieces = [
        piece((0.0, 0.0), (500.0, 0.0), 1),
        piece((1000.0, 200.0), (500.0 + JOIN * 0.5, 0.0), 1),
    ];
    let stops = [at(0, 50.0), at(1, 100.0)];
    let route = route::build(&pieces, &stops, false).unwrap();
    assert!(route.single_track);
    let out = &route.legs[0];
    // 450 along the first, then the second from its end back to 100.
    let second = pieces[1].line[0].distance(*pieces[1].line.last().unwrap());
    let expected = 450.0 + (second - 100.0);
    assert!(
        (out.stops[1].along - expected).abs() < JOIN,
        "{} vs {expected}",
        out.stops[1].along
    );
    assert!(biggest_step(&out.line) < 4.0);
    // Going against the second railway's own way, its right-hand
    // platforms are on the train's left.
    assert!(out.stops[1].left_doors && !out.stops[1].right_doors);
    // The leg ends where the stop is.
    let stop = route::point_at(&pieces[1].line, &route::alongs_of(&pieces[1].line), 100.0);
    let end = *out.line.last().unwrap();
    assert!(DVec3::new(end.x - stop.x, 0.0, end.z - stop.z).length() < 1e-6);
}

#[test]
fn railways_that_do_not_meet_leave_a_gap_between_the_stops() {
    let pieces = [
        piece((0.0, 0.0), (500.0, 0.0), 1),
        piece((520.0, 0.0), (1000.0, 0.0), 1),
    ];
    let stops = [at(0, 50.0), at(0, 400.0), at(1, 300.0)];
    assert_eq!(
        route::build(&pieces, &stops, false),
        Err(Gap::NotJoined { from: 1, to: 2 })
    );
    assert_eq!(
        route::build(&pieces, &stops[..1], false),
        Err(Gap::TooFewStops)
    );
}

#[test]
fn a_train_never_doubles_back_through_a_sharp_join() {
    // A spur leaving the main line's end at a hairpin.
    let pieces = [
        piece((0.0, 0.0), (500.0, 0.0), 1),
        piece((500.0, 0.0), (0.0, 30.0), 1),
    ];
    let stops = [at(0, 50.0), at(1, 400.0)];
    assert_eq!(
        route::build(&pieces, &stops, false),
        Err(Gap::NotJoined { from: 0, to: 1 })
    );
}

#[test]
fn a_looped_line_goes_round_without_turning_back() {
    // A ring of twelve railways, 30 degrees between each and the next.
    let corner = |k: usize| {
        let a = k as f64 * std::f64::consts::TAU / 12.0;
        (300.0 * a.cos(), 300.0 * a.sin())
    };
    let pieces: Vec<RailPiece> = (0..12)
        .map(|k| piece(corner(k), corner(k + 1), 2))
        .collect();
    let side = pieces[0].line[0].distance(*pieces[0].line.last().unwrap());
    let stops = [at(0, 50.0), at(3, 50.0), at(6, 50.0), at(9, 50.0)];
    let route = route::build(&pieces, &stops, true).unwrap();
    assert!(route.looped);
    assert_eq!(route.legs.len(), 1);
    let leg = &route.legs[0];
    assert_eq!(
        leg.stops.iter().map(|s| s.stop).collect::<Vec<_>>(),
        [0, 1, 2, 3]
    );
    // Round once, back to where it began.
    let length = *leg.alongs.last().unwrap();
    assert!((length - 12.0 * side).abs() < 0.05 * length, "{length}");
    assert!(leg.line[0].distance(*leg.line.last().unwrap()) < 1e-6);
    // A stop every three sides.
    for pair in leg.stops.windows(2) {
        let gap = pair[1].along - pair[0].along;
        assert!((gap - 3.0 * side).abs() < 0.05 * gap, "{gap}");
    }
}

#[test]
fn one_railway_drawn_as_a_ring_makes_a_loop() {
    let ring: Vec<DVec3> = (0..=72)
        .map(|k| {
            let a = k as f64 * std::f64::consts::TAU / 72.0;
            DVec3::new(300.0 * a.cos(), 0.0, 300.0 * a.sin())
        })
        .collect();
    let pieces = [RailPiece {
        line: ring,
        middles: vec![0.0],
        rail_top: 2.0,
        tilts: Vec::new(),
    }];
    let route = route::build(&pieces, &[at(0, 100.0), at(0, 1000.0)], true).unwrap();
    let leg = &route.legs[0];
    let length = *leg.alongs.last().unwrap();
    let round = *route::alongs_of(&pieces[0].line).last().unwrap();
    assert!((length - round).abs() < 1.0, "{length} vs {round}");
    assert!(route.single_track);
}

#[test]
fn a_line_runs_as_many_trains_as_it_needs_to_come_every_few_minutes() {
    assert_eq!(vehicles_needed(1800.0, 6.0), 5);
    assert_eq!(vehicles_needed(1801.0, 6.0), 6);
    assert_eq!(vehicles_needed(60.0, 10.0), 1);
    assert_eq!(vehicles_needed(1.0e6, 1.0), MOST_VEHICLES);
}

fn set(world: &mut World, id: InstanceId, name: &str, value: Value) {
    world.set_property(id, name, value).unwrap();
}

fn railway(world: &mut World, points: &[(f32, f32)], station: Option<(&str, f64)>) -> InstanceId {
    let workspace = world.workspace();
    let spline = world.create(ClassName::Spline).unwrap();
    world.set_parent(spline, Some(workspace)).unwrap();
    for &(x, z) in points {
        let point = world.create(ClassName::SplinePoint).unwrap();
        set(
            world,
            point,
            "Position",
            Value::Vector3(Vector3::new(x, 0.0, z)),
        );
        world.set_parent(point, Some(spline)).unwrap();
    }
    let path = world.create(ClassName::TerrainPath).unwrap();
    world.set_parent(path, Some(spline)).unwrap();
    for (name, value) in PathPreset::DoubleTrack.properties() {
        set(world, path, name, value);
    }
    if let Some((name, at)) = station {
        set(
            world,
            path,
            "Platforms",
            Value::EnumItem(EnumItem {
                enum_name: "TerrainPathPlatforms".to_owned(),
                item: "Both".to_owned(),
            }),
        );
        set(world, path, "PlatformAt", Value::Number(at));
        set(world, path, "StationName", Value::String(name.to_owned()));
    }
    path
}

fn stop(world: &mut World, line: InstanceId, x: f32, z: f32, name: &str) -> InstanceId {
    let id = world.create(ClassName::TransitStop).unwrap();
    world.set_parent(id, Some(line)).unwrap();
    set(
        world,
        id,
        "Position",
        Value::Vector3(Vector3::new(x, 0.0, z)),
    );
    if !name.is_empty() {
        set(world, id, "StopName", Value::String(name.to_owned()));
    }
    id
}

#[test]
fn a_line_takes_its_stops_names_from_their_stations_and_finds_its_route() {
    let mut world = World::new();
    let workspace = world.workspace();
    railway(
        &mut world,
        &[(0.0, 0.0), (1000.0, 0.0)],
        Some(("Elm Park", 0.2)),
    );
    railway(
        &mut world,
        &[(1000.0, 0.0), (2000.0, 0.0)],
        Some(("Harbor Point", 0.8)),
    );
    let line = world.create(ClassName::TransitLine).unwrap();
    world.set_parent(line, Some(workspace)).unwrap();
    let first = stop(&mut world, line, 210.0, 30.0, "");
    stop(&mut world, line, 1500.0, -20.0, "Mill Street");
    stop(&mut world, line, 1790.0, 25.0, "");
    let found = line_route(&world, line);
    assert!(found.problems.is_empty(), "{:?}", found.problems);
    let names: Vec<&str> = found.stops.iter().map(|s| s.name.as_str()).collect();
    assert_eq!(names, ["Elm Park", "Mill Street", "Harbor Point"]);
    assert_eq!(found.stops[0].id, first);
    let route = found.route.unwrap();
    assert_eq!(route.legs.len(), 2);
    // From Elm Park's middle (200) to Harbor Point's (1800).
    let out = &route.legs[0];
    let span = out.stops[2].along - out.stops[0].along;
    assert!((span - 1600.0).abs() < 5.0, "{span}");
    // Both stations have platforms both sides of the double track, so a
    // train's doors open on its own track's side only (they said "both
    // sides" until the 2026-12-30 rider walk); Mill Street isn't a
    // station.
    assert!(out.stops[0].left_doors != out.stops[0].right_doors);
    assert!(!out.stops[1].left_doors && !out.stops[1].right_doors);
}

#[test]
fn stops_at_station_objects_take_their_names_platforms_and_places() {
    let mut world = World::new();
    let workspace = world.workspace();
    let track = railway(&mut world, &[(0.0, 0.0), (2000.0, 0.0)], None);
    // Two Stations on the one railway, as the Transit panel's clicks make.
    let elm = crate::rail::station::station_at(&mut world, track, 300.0, "Elm Park");
    crate::rail::station::station_at(&mut world, track, 1500.0, "Harbor Point");
    let line = world.create(ClassName::TransitLine).unwrap();
    world.set_parent(line, Some(workspace)).unwrap();
    // One stop names its Station; the other is only near the second.
    let first = stop(&mut world, line, 0.0, 0.0, "");
    set(&mut world, first, "Station", Value::Instance(Some(elm)));
    stop(&mut world, line, 1520.0, 20.0, "");
    let found = line_route(&world, line);
    assert!(found.problems.is_empty(), "{:?}", found.problems);
    let names: Vec<&str> = found.stops.iter().map(|s| s.name.as_str()).collect();
    assert_eq!(names, ["Elm Park", "Harbor Point"]);
    let route = found.route.unwrap();
    let (out, back) = (&route.legs[0], &route.legs[1]);
    // Each stop is its station's middle; its platforms are both sides of
    // the double track, and the doors open onto the one beside the
    // train's own track.
    let span = out.stops[1].along - out.stops[0].along;
    assert!((span - 1200.0).abs() < 5.0, "{span}");
    assert!(
        out.stops.iter().all(|s| s.left_doors != s.right_doors),
        "{:?}",
        out.stops
    );
    // Seen the way each goes, both legs keep to the right-hand track, so
    // past the first stop the platform is on the right.
    assert!(out.stops[1].right_doors, "{:?}", out.stops);
    assert!(back.stops[1].right_doors, "{:?}", back.stops);
    // At each end it stands on the track it came in on, the left one the
    // way it now goes (it crosses over after), so the doors open on the
    // left there: the platform beside that track, not across the other
    // (2026-12-30 walk: they opened onto the other track).
    assert!(out.stops[0].left_doors, "{:?}", out.stops);
    assert!(back.stops[0].left_doors, "{:?}", back.stops);
}

#[test]
fn a_line_says_in_words_what_keeps_it_from_running() {
    let mut world = World::new();
    let workspace = world.workspace();
    railway(
        &mut world,
        &[(0.0, 0.0), (1000.0, 0.0)],
        Some(("Elm Park", 0.2)),
    );
    railway(
        &mut world,
        &[(1100.0, 0.0), (2000.0, 0.0)],
        Some(("Harbor Point", 0.8)),
    );
    let line = world.create(ClassName::TransitLine).unwrap();
    world.set_parent(line, Some(workspace)).unwrap();
    stop(&mut world, line, 200.0, 0.0, "");
    let found = line_route(&world, line);
    assert!(
        found.problems[0]
            .text
            .starts_with("A line needs at least two stops")
    );
    let far = stop(&mut world, line, 1800.0, 0.0, "");
    let found = line_route(&world, line);
    assert_eq!(found.problems.len(), 1);
    assert_eq!(found.problems[0].stop, Some(far));
    assert_eq!(
        found.problems[0].text,
        "No railway joins Elm Park to Harbor Point: draw one between them, its ends meeting the other railways' ends."
    );
    let lost = stop(&mut world, line, 500.0, 900.0, "Nowhere");
    let found = line_route(&world, line);
    assert_eq!(found.problems[0].stop, Some(lost));
    assert!(
        found.problems[0]
            .text
            .starts_with("Nowhere isn't at a railway")
    );
}

#[test]
fn a_click_calls_at_a_station_puts_a_new_one_or_says_why_not() {
    use crate::rail::station::{STATION_LENGTH, TooClose};
    let mut world = World::new();
    let track = railway(&mut world, &[(0.0, 0.0), (3000.0, 0.0)], None);
    let elm = crate::rail::station::station_at(&mut world, track, 1000.0, "Elm Park");
    // On Elm Park's platforms: call there.
    match station_click(&world, DVec3::new(1010.0, 0.0, 5.0), STATION_LENGTH) {
        Some(StationClick::At(s)) => assert_eq!(s.id, elm),
        other => panic!("{other:?}"),
    }
    // Well clear of it: a new one, its platforms round the click.
    match station_click(&world, DVec3::new(2000.0, 0.0, -5.0), STATION_LENGTH) {
        Some(StationClick::New {
            railway,
            along,
            footprint,
            ..
        }) => {
            assert_eq!(railway, track);
            assert!((along - 2000.0).abs() < 1.0, "{along}");
            assert!(footprint.from < along && along < footprint.to);
            assert!(!footprint.outline.is_empty());
        }
        other => panic!("{other:?}"),
    }
    // Just past Elm Park's end: too near it.
    let near = station_click(
        &world,
        DVec3::new(1000.0 + 140.0 / 0.35 / 2.0 + 20.0, 0.0, 0.0),
        STATION_LENGTH,
    );
    assert!(
        matches!(
            &near,
            Some(StationClick::Blocked { why: TooClose::NearStation { .. }, outline })
                if !outline.is_empty()
        ),
        "{near:?}"
    );
    // Far from any railway: nothing.
    assert_eq!(
        station_click(&world, DVec3::new(500.0, 0.0, 900.0), STATION_LENGTH),
        None
    );
}

/// Paul (2026-12-30): a station inserted on a track "overlaps a
/// pre-existing station". Placed, it goes as near the click as it fits
/// clear of the others, on the track picked if there is one.
#[test]
fn a_placed_station_never_overlaps_another_and_keeps_to_the_track_picked() {
    use crate::rail::station::{STATION_GAP, STATION_LENGTH, TooClose, station_at, stations_on};
    let mut world = World::new();
    let track = railway(&mut world, &[(0.0, 0.0), (3000.0, 0.0)], None);
    station_at(&mut world, track, 1000.0, "Elm Park");
    let other = railway(&mut world, &[(0.0, 600.0), (3000.0, 600.0)], None);
    let gap = STATION_GAP / 0.35;
    // On Elm Park itself: just past one of its ends, the nearer.
    for click in [990.0, 1030.0] {
        match station_place(&world, DVec3::new(click, 0.0, 5.0), STATION_LENGTH, None) {
            Some(StationClick::New {
                railway, footprint, ..
            }) => {
                assert_eq!(railway, track);
                let elm = &stations_on(&world, track)[0];
                let apart = (elm.from - footprint.to).max(footprint.from - elm.to);
                assert!(apart >= gap && apart < gap + 1.0, "{apart}");
                assert_eq!(footprint.to < elm.from, click < 1000.0, "the nearer side");
            }
            other => panic!("{other:?}"),
        }
    }
    // Clear of it: where it was clicked.
    match station_place(&world, DVec3::new(2200.0, 0.0, 0.0), STATION_LENGTH, None) {
        Some(StationClick::New { along, .. }) => assert!((along - 2200.0).abs() < 1.0),
        other => panic!("{other:?}"),
    }
    // With the other track picked, a click by the first goes on it.
    match station_place(
        &world,
        DVec3::new(1000.0, 0.0, 0.0),
        STATION_LENGTH,
        Some(other),
    ) {
        Some(StationClick::New { railway, .. }) => assert_eq!(railway, other),
        other => panic!("{other:?}"),
    }
    // Far from any track, none picked: nothing here (a track of its own).
    assert_eq!(
        station_place(&world, DVec3::new(500.0, 0.0, 300.0), STATION_LENGTH, None),
        None
    );
    // Elm Park with Oak Hill just past its far end: the only room is past
    // Oak Hill, far from the click, so it says there's no room here
    // rather than going there (the 2026-12-30 walk).
    let mut crowded = world.clone();
    station_at(&mut crowded, track, 1000.0 + STATION_LENGTH + gap + 1.0, "Oak Hill");
    station_at(&mut crowded, track, 1000.0 - STATION_LENGTH - gap - 1.0, "Ash Lane");
    assert!(matches!(
        station_place(&crowded, DVec3::new(1000.0, 0.0, 5.0), STATION_LENGTH, None),
        Some(StationClick::Blocked { why: TooClose::NearStation { .. }, .. })
    ));
    // A short track with a station on it already: no room, and why.
    let short = railway(&mut world, &[(0.0, -900.0), (600.0, -900.0)], None);
    station_at(&mut world, short, 300.0, "Quarry Road");
    assert!(matches!(
        station_place(&world, DVec3::new(300.0, 0.0, -900.0), STATION_LENGTH, None),
        Some(StationClick::Blocked { .. })
    ));
}

/// Paul's case (2026-12-29): a double track ending at buffer stops, the
/// click 25 m from its end. It was refused, silently: a 6-car station
/// needs 140 m of platform and 10 m past each end.
#[test]
fn a_click_near_a_tracks_end_puts_the_station_where_it_fits_or_says_the_track_is_too_short() {
    use crate::rail::station::{TooClose, platform_for};
    let mut world = World::new();
    let long = platform_for(6);
    // 400 m of track: the click 25 m from its end slides inward.
    let track = railway(&mut world, &[(0.0, 0.0), (400.0 / 0.35, 0.0)], None);
    let end = 400.0 / 0.35;
    match station_click(&world, DVec3::new(end - 25.0 / 0.35, 0.0, 3.0), long) {
        Some(StationClick::New {
            railway,
            along,
            at,
            footprint,
        }) => {
            assert_eq!(railway, track);
            // As near the click as fits: its platforms end 10 m short.
            assert!(
                (footprint.to - (end - 10.0 / 0.35)).abs() < 0.5,
                "{footprint:?}"
            );
            assert!((at.x - along).abs() < 0.5, "{at} {along}");
        }
        other => panic!("{other:?}"),
    }
    // 95 m of track: too short for six cars, long enough for fewer.
    let mut world = World::new();
    railway(&mut world, &[(0.0, 0.0), (95.0 / 0.35, 0.0)], None);
    match station_click(&world, DVec3::new(70.0 / 0.35, 0.0, 0.0), long) {
        Some(StationClick::Blocked {
            why: TooClose::TooShort { metres, cars },
            outline,
        }) => {
            assert!((metres - 95.0).abs() < 1.0, "{metres}");
            assert!((1..6).contains(&cars), "{cars}");
            assert!(platform_for(cars) + 2.0 * 10.0 / 0.35 <= 95.0 / 0.35);
            assert!(platform_for(cars + 1) + 2.0 * 10.0 / 0.35 > 95.0 / 0.35);
            assert!(!outline.is_empty());
        }
        other => panic!("{other:?}"),
    }
}
