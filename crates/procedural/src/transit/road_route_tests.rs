//! Bus routes over roads: keeping right in the kerb lane, turning where
//! roads meet, never turning round on a road but at a dead end or the
//! line's end, and gaps where no road joins two stops.

use glam::DVec3;

use super::{RoadPiece, build};
use crate::transit::route::{Gap, StopOn};

/// A straight road from `a` to `b` (flat), 12 units wide, its kerb lane
/// 3 units right of the middle.
fn road(a: (f64, f64), b: (f64, f64)) -> RoadPiece {
    let (a, b) = (DVec3::new(a.0, 0.0, a.1), DVec3::new(b.0, 0.0, b.1));
    let n = (a.distance(b) / 4.0).ceil().max(1.0) as usize;
    RoadPiece {
        line: (0..=n).map(|k| a.lerp(b, k as f64 / n as f64)).collect(),
        half_width: 6.0,
        lane: 3.0,
    }
}

fn stop(road: usize, along: f64) -> StopOn {
    StopOn {
        railway: road,
        along,
        left: false,
        right: true,
        island: false,
    }
}

fn length(line: &[DVec3]) -> f64 {
    line.windows(2).map(|w| w[0].distance(w[1])).sum()
}

#[test]
fn a_bus_keeps_to_the_kerb_lane_out_and_back_and_stops_where_its_stops_are() {
    let pieces = [road((0.0, 0.0), (1000.0, 0.0))];
    let route = build(&pieces, &[stop(0, 100.0), stop(0, 900.0)], false).unwrap();
    assert_eq!(route.legs.len(), 2, "out and back");
    let (out, back) = (&route.legs[0], &route.legs[1]);
    // Going +X its right is +Z; coming back, -Z.
    assert!(out.line.iter().all(|p| (p.z - 3.0).abs() < 1e-6));
    assert!(back.line.iter().all(|p| (p.z + 3.0).abs() < 1e-6));
    assert!((out.line[0].x - 100.0).abs() < 1e-6);
    assert!((back.line[0].x - 900.0).abs() < 1e-6);
    let alongs: Vec<f64> = out.stops.iter().map(|s| s.along).collect();
    assert_eq!(out.stops.len(), 2);
    assert!(
        alongs[0].abs() < 1e-6 && (alongs[1] - 800.0).abs() < 1e-6,
        "{alongs:?}"
    );
    assert!(out.stops.iter().all(|s| s.right_doors && !s.left_doors));
    assert_eq!(
        back.stops.iter().map(|s| s.stop).collect::<Vec<_>>(),
        [1, 0]
    );
}

#[test]
fn a_bus_turns_where_one_road_ends_on_another() {
    // A main road along X, a side road ending on its middle from +Z.
    let pieces = [
        road((0.0, 0.0), (1000.0, 0.0)),
        road((500.0, 400.0), (500.0, 5.0)),
    ];
    let route = build(&pieces, &[stop(0, 100.0), stop(1, 100.0)], false).unwrap();
    let out = &route.legs[0];
    let last = *out.line.last().unwrap();
    // It ends on the side road, 100 along it from its far end, in the lane
    // heading back toward the main road's... or away, whichever is nearer.
    assert!((last.z - 300.0).abs() < 1.0, "{last}");
    let run = length(&out.line);
    assert!(run > 400.0 + 290.0 && run < 400.0 + 320.0, "{run}");
}

#[test]
fn roads_meeting_end_to_end_at_a_corner_join() {
    let pieces = [
        road((0.0, 0.0), (500.0, 0.0)),
        road((500.0, 0.0), (500.0, 500.0)),
    ];
    let route = build(&pieces, &[stop(0, 50.0), stop(1, 450.0)], true).unwrap();
    assert_eq!(route.legs.len(), 1, "a loop is one leg");
    assert_eq!(route.legs[0].stops.len(), 2);
}

#[test]
fn nothing_joins_two_roads_apart() {
    let pieces = [
        road((0.0, 0.0), (500.0, 0.0)),
        road((0.0, 300.0), (500.0, 300.0)),
    ];
    let gap = build(&pieces, &[stop(0, 50.0), stop(1, 50.0)], false).unwrap_err();
    assert_eq!(gap, Gap::NotJoined { from: 0, to: 1 });
    let gap = build(&pieces, &[stop(0, 50.0)], false).unwrap_err();
    assert_eq!(gap, Gap::TooFewStops);
}

#[test]
fn a_bus_never_turns_round_at_a_stop_on_the_way_but_at_a_dead_end() {
    let pieces = [road((0.0, 0.0), (1000.0, 0.0))];
    // 100, then 900, then back to 500: it goes on to the road's end and
    // turns round there before coming back to 500.
    let route = build(
        &pieces,
        &[stop(0, 100.0), stop(0, 900.0), stop(0, 500.0)],
        false,
    )
    .unwrap();
    let out = &route.legs[0];
    let run = out.alongs.last().copied().unwrap();
    assert!(run > 800.0 + 2.0 * 100.0 + 400.0 - 10.0, "{run}");
    let farthest = out.line.iter().map(|p| p.x).fold(f64::MIN, f64::max);
    assert!(farthest > 990.0, "it turned round at the end: {farthest}");
}
