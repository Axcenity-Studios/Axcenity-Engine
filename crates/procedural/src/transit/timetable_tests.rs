//! A line's timetable: where its trains are and when they come to each
//! stop, the same answer for trains and boards.

use axcenity_core::Color3;
use glam::DVec3;

use super::super::route::{Leg, Route, RouteStop};
use super::super::{LineSettings, Mode};
use super::{LineTimetable, when_words};

fn settings(every: f64) -> LineSettings {
    LineSettings {
        name: "Copper Line".into(),
        color: Color3::new(0.72, 0.42, 0.2),
        mode: Mode::Metro,
        badge: "C".into(),
        every,
        looped: false,
        cars: 6,
        speed_kmh: 72.0,
        stop_secs: 20.0,
    }
}

/// A leg along X, `length` units, with stops at `alongs`.
fn leg(length: f64, alongs: &[f64], first: usize) -> Leg {
    let points = 101;
    let line: Vec<DVec3> = (0..points)
        .map(|k| DVec3::new(length * k as f64 / (points - 1) as f64, 0.0, 0.0))
        .collect();
    let along_of: Vec<f64> = line.iter().map(|p| p.x).collect();
    Leg {
        line,
        alongs: along_of,
        stops: alongs
            .iter()
            .enumerate()
            .map(|(k, &along)| RouteStop {
                along,
                stop: first + k,
                left_doors: true,
                right_doors: false,
            })
            .collect(),
        turns: Vec::new(),
        crossovers: Vec::new(),
        rail_crossovers: Vec::new(),
        level_crossings: Vec::new(),
    }
}

fn there_and_back() -> Route {
    Route {
        legs: vec![
            leg(1000.0, &[0.0, 500.0, 1000.0], 0),
            leg(1000.0, &[0.0, 500.0, 1000.0], 2),
        ],
        looped: false,
        single_track: false,
    }
}

#[test]
fn a_turn_back_round_is_four_runs_and_four_waits() {
    let table = LineTimetable::new(&there_and_back(), &settings(6.0)).unwrap();
    let run = table.run_seconds(500.0);
    let expect = 4.0 * run + 4.0 * 20.0;
    assert!(
        (table.period - expect).abs() < 1e-6,
        "{} {expect}",
        table.period
    );
    // 20 m/s with 0.9 m/s² ease: 175 m takes a little over 30 s.
    assert!(run > 25.0 && run < 40.0, "{run}");
    // Enough trains to come every 6 minutes at most.
    assert!(table.headway <= 360.0 + 1e-6);
    assert_eq!(
        table.trains,
        super::super::vehicles_needed(table.period, 6.0)
    );
}

#[test]
fn a_train_stands_at_each_stop_when_the_board_says_it_is_there() {
    let table = LineTimetable::new(&there_and_back(), &settings(6.0)).unwrap();
    let mut seen = 0;
    let step = 0.5;
    let mut t = 0.0;
    while t < table.period {
        let place = table.place(table.phase(0, t));
        if let Some(k) = place.standing {
            seen += 1;
            let leg = &there_and_back().legs[place.leg];
            assert!((place.along - leg.stops[k].along).abs() < 1e-6);
            assert_eq!(table.next_at(place.leg, k, t), Some(0.0), "at {t}");
        }
        t += step;
    }
    assert!(seen > 0);
}

#[test]
fn trains_run_on_from_stop_to_stop_without_jumping() {
    let table = LineTimetable::new(&there_and_back(), &settings(6.0)).unwrap();
    let mut last = table.place(0.0);
    let mut t = 0.25;
    while t < table.period {
        let place = table.place(t);
        if place.leg == last.leg {
            let moved = place.along - last.along;
            // Never back, never more than top speed allows (20 m/s).
            assert!(
                (-1e-6..=0.25 * 20.0 / 0.35 + 1e-6).contains(&moved),
                "{t}: {moved}"
            );
        } else {
            assert_eq!(place.leg, last.leg + 1, "{t}");
        }
        last = place;
        t += 0.25;
    }
}

#[test]
fn the_next_train_is_the_one_a_headway_behind() {
    let table = LineTimetable::new(&there_and_back(), &settings(3.0)).unwrap();
    assert!(table.trains > 1);
    let now = 1_798_000_000.0;
    let a = table.phase(1, now);
    let b = table.phase(0, now - table.headway);
    assert!((a - b).abs() < 1e-6);
    // Just after one leaves the middle stop, the next is a headway away,
    // less the wait.
    let mut now = now;
    while table.next_at(0, 1, now) == Some(0.0) {
        now += 5.0;
    }
    let arrive = now + table.next_at(0, 1, now).unwrap();
    assert_eq!(table.next_at(0, 1, arrive + 1.0), Some(0.0));
    let after = arrive + 20.0 + 0.5;
    let next = table.next_at(0, 1, after).unwrap();
    assert!((next - (table.headway - 20.5)).abs() < 1e-6, "{next}");
}

#[test]
fn a_loop_comes_round_to_its_first_stop_without_turning_back() {
    let route = Route {
        legs: vec![leg(1200.0, &[100.0, 500.0, 900.0], 0)],
        looped: true,
        single_track: false,
    };
    let table = LineTimetable::new(&route, &settings(6.0)).unwrap();
    let run = table.run_seconds(400.0);
    assert!((table.period - (3.0 * run + 3.0 * 20.0)).abs() < 1e-6);
    // Nearly round from the last stop to the first: past the line's end,
    // so near its start.
    let late = table.place(table.period - run * 0.1);
    assert!(late.along < 100.0 && late.leg == 0, "{late:?}");
    let place = table.place(0.0);
    assert_eq!(place.standing, Some(0));
}

#[test]
fn boards_count_down_in_minutes_then_say_arriving() {
    assert_eq!(when_words(300.0), "5 min");
    assert_eq!(when_words(61.0), "2 min");
    assert_eq!(when_words(45.0), "1 min");
    assert_eq!(when_words(20.0), "Arriving");
    assert_eq!(when_words(0.0), "Arriving");
}

#[test]
fn shifting_the_clock_brings_a_train_to_the_first_stop_soon() {
    let table = LineTimetable::new(&there_and_back(), &settings(4.0)).unwrap();
    for k in 0..40 {
        let now = 1_798_000_000.0 + k as f64 * 17.3;
        let shift = table.shift_to_arrive(0, 0, now, 5.0).unwrap();
        assert!(shift <= 0.0 && shift > -table.headway, "{shift}");
        let clock = |real: f64| real + shift;
        // A train is on its way 4 s after Play and standing there by 5.5 s.
        assert!(table.next_at(0, 0, clock(now + 4.0)).unwrap() > 0.5);
        assert_eq!(table.next_at(0, 0, clock(now + 5.5)), Some(0.0));
        let standing = (0..table.trains).any(|t| {
            table
                .place(table.phase(t, clock(now + 5.5)))
                .standing
                .is_some()
        });
        assert!(standing);
    }
}
