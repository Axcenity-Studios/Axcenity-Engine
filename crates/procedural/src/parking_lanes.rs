//! Parking lanes painted along a street's curbs (`ParkingLanes`): a 2.4 m
//! lane inside each gutter where cars park along the curb, set off from
//! the travel lanes by a solid white line (the road's edge line, where it
//! has them), with a tick from that line to the curb every 6.1 m marking
//! each space. They stop 6 m short of a junction, where no one may park.
//! Any bike lanes go inside them, and the travel lanes share what's left
//! (`roads::curb_side`), each at least 3 m: a road too narrow for that has
//! none ([`width_for`] says how wide it must be). Laid by `roads.rs` with
//! the other paint.

use axcenity_mesh_edit::profile::Body;
use glam::DVec3;

use crate::bikeways::{BikeLane, LEAST_TRAVEL_LANE, Lane};
use crate::paths::{GUTTER, PathSettings, Surface};
use crate::roads::{EDGE_LINE_IN, LINE_WIDTH, MEDIAN_LINE};

/// Units across a parking lane (2.4 m), along a space (6.1 m), and kept
/// clear before a junction (6 m).
pub const PARKING_LANE: f64 = 2.4 / 0.35;
const SPACE: f64 = 6.1 / 0.35;
const KEEP_CLEAR: f64 = 6.0 / 0.35;
/// A space's tick: 100 mm of paint.
const TICK: f64 = 0.1 / 0.35;

/// Units the parking lanes take from each side of `path` inside its
/// gutter, `usable` units out from its line: [`PARKING_LANE`] when it has
/// them and its travel lanes keep 3 m each beside them, else nothing.
pub(crate) fn room(path: &PathSettings, usable: f64) -> f64 {
    if !path.parking_lanes || !matches!(path.surface, Surface::Asphalt | Surface::Concrete) {
        return 0.0;
    }
    let inner = if path.median { MEDIAN_LINE } else { 0.0 };
    let edge = if path.edge_lines { EDGE_LINE_IN } else { 0.0 };
    let lanes = f64::from(path.lanes_each_way.max(1));
    let travel = usable - PARKING_LANE - edge - path.bike_lanes.room() - inner;
    if travel / lanes >= LEAST_TRAVEL_LANE {
        PARKING_LANE
    } else {
        0.0
    }
}

/// The narrowest `Width` a road of `lanes` each way (with curbs, edge
/// lines, a median and `bike` lanes as given) can have parking lanes in.
pub fn width_for(lanes: u32, curbs: bool, edge_lines: bool, median: bool, bike: BikeLane) -> f32 {
    let mut half = f64::from(lanes.max(1)) * LEAST_TRAVEL_LANE + bike.room() + PARKING_LANE;
    if median {
        half += MEDIAN_LINE;
    }
    if edge_lines {
        half += EDGE_LINE_IN + LINE_WIDTH / 2.0;
    }
    if curbs {
        half += f64::from(GUTTER);
    }
    (2.0 * half).ceil() as f32
}

/// What one side's parking lane paints along `run` (`left` or not), a
/// stretch of the road's line between junctions, its outer edge `curb`
/// units out from the line, `meets` saying which of its ends (its first
/// point, its last) a junction cuts: its line (unless the road's edge line
/// is there) and a tick to the curb at each space's end, kept clear of
/// each junction.
pub(crate) fn marks(
    path: &PathSettings,
    curb: f64,
    run: &[DVec3],
    meets: [bool; 2],
    left: bool,
    top: f64,
) -> Body {
    let mut body = Body::default();
    let lane = Lane::new(run, left, top);
    let length = lane.length;
    // From where traffic on this side comes in to where it leaves.
    let (first, last) = if left {
        (meets[1], meets[0])
    } else {
        (meets[0], meets[1])
    };
    let from = if first { KEEP_CLEAR } else { 0.0 };
    let to = length - if last { KEEP_CLEAR } else { 0.0 };
    if to - from < SPACE {
        return body;
    }
    let half = LINE_WIDTH / 2.0;
    let line = curb - PARKING_LANE;
    if !path.edge_lines {
        lane.strip((from, to), (line - half, line + half), &mut body);
    }
    // A tick at each end of each whole space, spaces laid from the middle
    // of the stretch out so both ends keep alike.
    let spaces = ((to - from) / SPACE).floor();
    let start = from + (to - from - spaces * SPACE) / 2.0;
    for k in 0..=spaces as usize {
        let at = start + k as f64 * SPACE;
        lane.strip((at - TICK / 2.0, at + TICK / 2.0), (line, curb), &mut body);
    }
    body
}
