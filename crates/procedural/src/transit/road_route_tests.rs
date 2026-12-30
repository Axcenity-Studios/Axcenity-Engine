//! Bus routes over roads: keeping right in the kerb lane, calling at the
//! side of each stop on its right, turning where roads meet, driving
//! round a block to the other side at a line's end, never turning round
//! on a road but at a dead end, and gaps where no road joins two stops.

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

/// A stop `along` road `road`, on neither side in particular.
fn stop(road: usize, along: f64) -> StopOn {
    StopOn {
        railway: road,
        along,
        left: false,
        right: false,
        island: false,
        half: 0.0,
    }
}

/// A stop on the road's right (seen going forward along it), or its left.
fn side(road: usize, along: f64, right: bool) -> StopOn {
    StopOn {
        right,
        left: !right,
        ..stop(road, along)
    }
}

/// Each stop by itself.
fn singles(n: usize) -> Vec<Vec<usize>> {
    (0..n).map(|k| vec![k]).collect()
}

fn length(line: &[DVec3]) -> f64 {
    line.windows(2).map(|w| w[0].distance(w[1])).sum()
}

#[test]
fn a_bus_keeps_to_the_kerb_lane_and_calls_at_each_side_of_a_stop_one_way_each() {
    let pieces = [road((0.0, 0.0), (1000.0, 0.0))];
    // Mill Lane at 100 (+Z side, the right going +X) and across at 120;
    // Quarry Road at 900 and across at 920.
    let stops = [
        side(0, 100.0, true),
        side(0, 120.0, false),
        side(0, 900.0, true),
        side(0, 920.0, false),
    ];
    let route = build(&pieces, &stops, &[vec![0, 1], vec![2, 3]], false).unwrap();
    assert_eq!(route.legs.len(), 2, "out and back");
    let (out, back) = (&route.legs[0], &route.legs[1]);
    let called = |leg: &super::Leg| leg.stops.iter().map(|s| s.stop).collect::<Vec<_>>();
    assert_eq!(called(out), [0, 2], "going +X: the +Z side");
    assert_eq!(called(back), [3, 1], "coming back: the -Z side");
    // Going +X its right is +Z, from Mill Lane to Quarry Road.
    let to_last = out.stops[1].along;
    assert!((to_last - 800.0).abs() < 1e-6, "{to_last}");
    assert!(
        out.line
            .iter()
            .take_while(|p| p.x < 900.0)
            .all(|p| (p.z - 3.0).abs() < 1e-6)
    );
    assert!(out.stops.iter().all(|s| s.right_doors && !s.left_doors));
    // On past Quarry Road to the dead end, round out of sight there, and
    // back to its other side, where the way back begins.
    assert_eq!(out.turns.len(), 1, "{:?}", out.turns);
    assert!((out.turns[0] - 900.0).abs() < 1.0, "{:?}", out.turns);
    let end = *out.line.last().unwrap();
    assert!(
        (end.x - 920.0).abs() < 1e-6 && (end.z + 3.0).abs() < 1e-6,
        "{end}"
    );
    assert!(
        (back.line[0] - end).length() < 1e-6,
        "the way back starts there"
    );
    let start = *back.line.last().unwrap();
    assert!(
        (start - out.line[0]).length() < 1e-6,
        "and comes round to the first"
    );
}

#[test]
fn at_the_end_a_bus_drives_round_a_block_to_the_other_side() {
    // A street along X; near its end a block: up at 1000, along at z 200,
    // and down to the street at 800.
    let pieces = [
        road((0.0, 0.0), (1000.0, 0.0)),
        road((1000.0, 0.0), (1000.0, 200.0)),
        road((1000.0, 200.0), (800.0, 200.0)),
        road((800.0, 200.0), (800.0, 6.0)),
    ];
    let stops = [
        side(0, 100.0, true),
        side(0, 120.0, false),
        side(0, 700.0, true),
        side(0, 720.0, false),
    ];
    let route = build(&pieces, &stops, &[vec![0, 1], vec![2, 3]], false).unwrap();
    let out = &route.legs[0];
    assert!(out.turns.is_empty(), "round the block: {:?}", out.turns);
    let farthest = out.line.iter().map(|p| p.z).fold(f64::MIN, f64::max);
    assert!(farthest > 190.0, "it went round the block: {farthest}");
    // At the street's other end there's no block, so it turns round at
    // the dead end, out of sight.
    assert_eq!(route.legs[1].turns.len(), 1);
}

#[test]
fn a_bus_turns_where_one_road_ends_on_another() {
    // A main road along X, a side road ending on its middle from +Z.
    let pieces = [
        road((0.0, 0.0), (1000.0, 0.0)),
        road((500.0, 400.0), (500.0, 5.0)),
    ];
    let route = build(
        &pieces,
        &[stop(0, 100.0), stop(1, 100.0)],
        &singles(2),
        false,
    )
    .unwrap();
    let out = &route.legs[0];
    // To the side road, 100 along it from its far end (z 300).
    let to_last = out.stops[1].along;
    assert!(
        to_last > 400.0 + 290.0 && to_last < 400.0 + 320.0,
        "{to_last}"
    );
    assert!(length(&out.line) > to_last);
}

#[test]
fn roads_meeting_end_to_end_at_a_corner_join() {
    let pieces = [
        road((0.0, 0.0), (500.0, 0.0)),
        road((500.0, 0.0), (500.0, 500.0)),
    ];
    let route = build(&pieces, &[stop(0, 50.0), stop(1, 450.0)], &singles(2), true).unwrap();
    assert_eq!(route.legs.len(), 1, "a loop is one leg");
    assert_eq!(route.legs[0].stops.len(), 2);
}

#[test]
fn nothing_joins_two_roads_apart() {
    let pieces = [
        road((0.0, 0.0), (500.0, 0.0)),
        road((0.0, 300.0), (500.0, 300.0)),
    ];
    let gap = build(&pieces, &[stop(0, 50.0), stop(1, 50.0)], &singles(2), false).unwrap_err();
    assert_eq!(gap, Gap::NotJoined { from: 0, to: 1 });
    let gap = build(&pieces, &[stop(0, 50.0)], &singles(1), false).unwrap_err();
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
        &singles(3),
        false,
    )
    .unwrap();
    let out = &route.legs[0];
    let to_last = out.stops[2].along;
    assert!(to_last > 800.0 + 2.0 * 100.0 + 400.0 - 10.0, "{to_last}");
    let farthest = out.line.iter().map(|p| p.x).fold(f64::MIN, f64::max);
    assert!(farthest > 990.0, "it turned round at the end: {farthest}");
    assert!(!out.turns.is_empty(), "out of sight as it does");
}

#[test]
fn whichever_side_was_clicked_the_bus_calls_at_the_one_on_its_right() {
    let pieces = [road((0.0, 0.0), (1000.0, 0.0))];
    // Clicked on the -Z side; their other sides on +Z.
    let stops = [
        side(0, 100.0, false),
        side(0, 120.0, true),
        side(0, 900.0, false),
        side(0, 880.0, true),
    ];
    let route = build(&pieces, &stops, &[vec![0, 1], vec![2, 3]], false).unwrap();
    let called: Vec<usize> = route.legs[0].stops.iter().map(|s| s.stop).collect();
    assert_eq!(called, [1, 3], "the +Z sides going +X");
}
