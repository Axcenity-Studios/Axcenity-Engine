//! What a line's trains say, and that each announcement comes while the
//! train is where it speaks of.

use axcenity_core::Color3;
use glam::DVec3;

use super::super::route::{Leg, Route, RouteStop};
use super::super::timetable::LineTimetable;
use super::super::{LineSettings, Mode};
use super::*;

fn settings(looped: bool) -> LineSettings {
    LineSettings {
        name: "Copper Line".into(),
        color: Color3::new(0.72, 0.42, 0.2),
        mode: Mode::Metro,
        badge: "C".into(),
        every: 6.0,
        looped,
        cars: 6,
        speed_kmh: 72.0,
        stop_secs: 20.0,
    }
}

/// A leg along X, `length` units, calling at `stops` (along, the line's
/// stop, doors left, doors right).
fn leg(length: f64, stops: &[(f64, usize, bool, bool)]) -> Leg {
    let line: Vec<DVec3> = (0..=100)
        .map(|k| DVec3::new(length * k as f64 / 100.0, 0.0, 0.0))
        .collect();
    Leg {
        alongs: line.iter().map(|p| p.x).collect(),
        line,
        stops: stops
            .iter()
            .map(|&(along, stop, left_doors, right_doors)| RouteStop {
                along,
                stop,
                left_doors,
                right_doors,
            })
            .collect(),
        turns: Vec::new(),
        crossovers: Vec::new(),
        rail_crossovers: Vec::new(),
        level_crossings: Vec::new(),
    }
}

/// Elm Park, Mill Street and Harbor Point, out and back; Mill Street's
/// platform is on the left going out and the right coming back.
fn there_and_back() -> Route {
    Route {
        legs: vec![
            leg(
                2000.0,
                &[
                    (0.0, 0, true, false),
                    (1000.0, 1, true, false),
                    (2000.0, 2, false, true),
                ],
            ),
            leg(
                2000.0,
                &[
                    (0.0, 2, true, false),
                    (1000.0, 1, false, true),
                    (2000.0, 0, true, true),
                ],
            ),
        ],
        looped: false,
        single_track: false,
    }
}

fn names() -> Vec<String> {
    ["Elm Park", "Mill Street", "Harbor Point"]
        .map(String::from)
        .to_vec()
}

fn changes() -> Vec<Vec<String>> {
    vec![vec![], vec!["Teal Line".to_owned()], vec![]]
}

fn said(route: &Route, looped: bool) -> (LineTimetable, Vec<Announcement>) {
    let table = LineTimetable::new(route, &settings(looped)).unwrap();
    let (names, changes) = (names(), changes());
    let stops = Stops {
        names: &names,
        changes: &changes,
    };
    let said = round(route, &table, "Copper Line", &stops, &Wording::default());
    (table, said)
}

#[test]
fn a_train_says_where_it_goes_each_next_stop_and_where_it_ends() {
    let (_, said) = said(&there_and_back(), false);
    let words: Vec<&str> = said.iter().map(|s| s.text.as_str()).collect();
    assert_eq!(
        words,
        [
            "This is a Copper Line train to Harbor Point.",
            "Please stand clear, the doors are closing.",
            "The next stop is Mill Street.",
            "Mill Street. Doors open on the left. Change here for the Teal Line.",
            "Please stand clear, the doors are closing.",
            "The next stop is Harbor Point, where this train ends.",
            "Harbor Point. Doors open on the right. This train ends here. Please take everything with you.",
            "This is a Copper Line train to Elm Park.",
            "Please stand clear, the doors are closing.",
            "The next stop is Mill Street.",
            "Mill Street. Doors open on the right. Change here for the Teal Line.",
            "Please stand clear, the doors are closing.",
            "The next stop is Elm Park, where this train ends.",
            "Elm Park. Doors open on both sides. This train ends here. Please take everything with you.",
        ]
    );
    let chimes: Vec<Chime> = said.iter().map(|s| s.chime).collect();
    assert_eq!(chimes[0], Chime::Attention);
    assert_eq!(chimes[1], Chime::Doors);
}

#[test]
fn each_announcement_comes_while_the_train_is_where_it_says() {
    let (table, said) = said(&there_and_back(), false);
    for s in &said {
        let place = table.place(s.at);
        match s.said {
            // Standing at the stop, doors open.
            Said::Welcome | Said::Closing => {
                assert_eq!((place.leg, place.standing), (s.leg, Some(s.stop)), "{s:?}")
            }
            // On the way, before the stop it names.
            Said::Next | Said::Arriving => {
                assert_eq!(place.standing, None, "{s:?}");
                assert_eq!(place.leg, s.leg, "{s:?}");
                let stop = &there_and_back().legs[s.leg].stops[s.stop];
                assert!(place.along < stop.along, "{s:?} at {place:?}");
            }
        }
        assert!((0.0..table.period).contains(&s.at));
    }
    // Its name is said 15 s before the train stops there.
    let mill = said
        .iter()
        .find(|s| s.said == Said::Arriving && s.leg == 0)
        .unwrap();
    assert_eq!(table.place(mill.at + ARRIVING_BEFORE).standing, Some(1));
    assert_eq!(table.place(mill.at + ARRIVING_BEFORE - 0.5).standing, None);
}

/// The rider walk (2026-12-30): on a short hop the stop's name came a
/// second after the doors closed, the train still at the last platform.
#[test]
fn on_a_short_hop_the_stop_is_named_no_sooner_than_half_way_there() {
    let route = Route {
        legs: vec![
            leg(300.0, &[(0.0, 0, true, false), (300.0, 1, true, false)]),
            leg(300.0, &[(0.0, 1, true, false), (300.0, 0, true, false)]),
        ],
        looped: false,
        single_track: false,
    };
    let (table, said) = said(&route, false);
    let times: Vec<(usize, usize, f64, f64)> = table.stop_times().collect();
    let left = times.iter().find(|t| (t.0, t.1) == (0, 0)).unwrap().3;
    let arrive = times.iter().find(|t| (t.0, t.1) == (0, 1)).unwrap().2;
    assert!(arrive - left < 2.0 * ARRIVING_BEFORE, "{left} {arrive}");
    let name = said
        .iter()
        .find(|s| s.said == Said::Arriving && s.leg == 0)
        .unwrap();
    assert!(
        name.at >= (left + arrive) / 2.0 - 1e-9,
        "{name:?} {left} {arrive}"
    );
    assert!(name.at < arrive);
}

#[test]
fn a_train_says_each_announcement_once_as_the_clock_passes_it() {
    let (table, said) = said(&there_and_back(), false);
    let now = 1_798_000_000.0;
    for train in 0..table.trains {
        // A round in 1/60 s frames says everything once.
        let mut heard = 0;
        let mut t = now;
        while t < now + table.period {
            heard += due(&said, &table, train, t, t + 1.0 / 60.0).count();
            t += 1.0 / 60.0;
        }
        assert_eq!(heard, said.len(), "train {train}");
    }
    // A clock that jumps or goes back says nothing.
    assert_eq!(due(&said, &table, 0, now, now + table.period).count(), 0);
    assert_eq!(due(&said, &table, 0, now, now - 1.0).count(), 0);
}

#[test]
fn a_loop_says_its_line_once_round_and_never_that_it_ends() {
    let route = Route {
        legs: vec![leg(
            3000.0,
            &[
                (0.0, 0, true, false),
                (1000.0, 1, true, false),
                (2000.0, 2, true, false),
            ],
        )],
        looped: true,
        single_track: false,
    };
    let (_, said) = said(&route, true);
    let welcomes: Vec<&str> = said
        .iter()
        .filter(|s| s.said == Said::Welcome)
        .map(|s| s.text.as_str())
        .collect();
    assert_eq!(welcomes, ["This is a Copper Line train."]);
    assert_eq!(said.iter().filter(|s| s.said == Said::Arriving).count(), 3);
    assert_eq!(said.iter().filter(|s| s.said == Said::Closing).count(), 3);
    assert!(said.iter().all(|s| !s.text.contains("ends")));
}

#[test]
fn the_chimes_are_short_wav_files_that_never_clip() {
    for chime in [Chime::Attention, Chime::Doors] {
        let bytes = chime_wav(chime);
        assert_eq!(&bytes[0..4], b"RIFF");
        assert_eq!(&bytes[8..16], b"WAVEfmt ");
        let samples = chime_samples(chime);
        assert_eq!(bytes.len(), 44 + samples.len() * 2);
        let seconds = samples.len() as f32 / CHIME_RATE as f32;
        assert!((0.5..2.5).contains(&seconds), "{chime:?} {seconds} s");
        let peak = samples.iter().fold(0.0f32, |m, s| m.max(s.abs()));
        assert!((0.2..0.95).contains(&peak), "{chime:?} peak {peak}");
    }
}

#[test]
fn a_platform_says_a_train_across_the_way_is_on_the_other_platform() {
    assert_eq!(
        platform_words("Copper Line", "Station 2"),
        "A Copper Line train to Station 2 is arriving."
    );
    assert_eq!(
        platform_words("Copper Line", "Station 2, other platform"),
        "On the other platform, a Copper Line train to Station 2 is arriving."
    );
}
