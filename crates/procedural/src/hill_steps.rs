//! Steps up a steep park path (`HillSteps`): where a path people walk
//! climbs steeper than [`STEEPEST_WALK`], it's laid as even steps about
//! 15 cm high, as on a hillside in a park. A painted path's are landscape
//! timbers across it, each holding back a tread of the path's own gravel
//! or earth; a concrete path's are cast concrete steps. They're only
//! seen: an unseen slab along their front edges (`StepsRamp`, see
//! [`RAMP_NAME`]) is walked on, so a character goes up and down them in
//! one smooth slope, not a bump at each step, as a floor plan's smooth
//! stairs are.
//!
//! Sizes are in units (0.35 m) along the path's line from its start.

use axcenity_core::{Color3, Material};
use axcenity_mesh_edit::profile::Body;
use glam::DVec3;

use crate::paths::{PathSettings, SURFACE_RISE, Surface};
use crate::roads::Piece;
use crate::structures::shapes::{add, hexahedron, right_of};

/// The steepest a path is walked up without steps (1 in 7, about 8°):
/// steeper than a ramp (1 in 12) and the comfortable most for a path
/// (1 in 10), and where park paths' steps start.
pub const STEEPEST_WALK: f64 = 1.0 / 7.0;
/// A step's rise it aims for (about 150 mm); each climb is shared out in
/// whole steps.
pub const RISER: f64 = 0.15 / 0.35;
/// The fewest steps worth laying: a climb of less is walked.
const FEWEST: usize = 2;
/// Units over which a path's slope is read at each point, either way: so
/// a bump in the ground doesn't make one step on its own.
const READ_OVER: f64 = 1.5;
/// The shortest tread (about 280 mm, a stair's least going).
const SHORTEST_GOING: f64 = 0.8;
/// Steep stretches closer than this are one flight.
const JOIN_WITHIN: f64 = 3.0;
/// A landscape timber: 100 mm along the path, and how far it reaches
/// below the ground at its front (held there by its stakes).
const TIMBER_ALONG: f64 = 0.1 / 0.35;
const BURY: f64 = 0.15 / 0.35;
/// How far a timber reaches past the path's edges, each side.
const TIMBER_PAST: f64 = 0.15 / 0.35;
/// How far a tread's gravel lies under its timber's top.
const TREAD_UNDER: f64 = 0.02 / 0.35;
/// Units thick the unseen slab is walked on by.
const RAMP: f64 = 0.2;
/// The name of the unseen piece steps are walked on by: the road maker
/// draws it clear (Transparency 1).
pub const RAMP_NAME: &str = "StepsRamp";

/// Weathered landscape timbers (treated pine gone grey-brown).
const TIMBER: Color3 = Color3::new(0.42, 0.35, 0.27);
const CONCRETE: Color3 = Color3::new(0.62, 0.62, 0.6);

/// Whether `path` is one people walk that lays steps where it's steep:
/// `HillSteps` on, no wider than a footpath (8 units, 2.8 m), no curbs
/// or sidewalks, painted or concrete, and not a two-track.
pub fn walked(path: &PathSettings) -> bool {
    path.hill_steps
        && path.width > 0.0
        && path.width <= 8.0
        && !path.curbs
        && path.sidewalk <= 0.0
        && matches!(path.surface, Surface::None | Surface::Concrete)
        && !path.wheel_tracks
}

/// One flight of steps: from `low` (units along the line, its foot) to
/// `high` (its head, either way along), climbing from height `bottom` to
/// `top` in `count` even steps, step `k`'s front edge `fronts[k]` along.
#[derive(Clone, Debug, PartialEq)]
pub struct Flight {
    pub low: f64,
    pub high: f64,
    pub bottom: f64,
    pub top: f64,
    pub count: usize,
    pub fronts: Vec<f64>,
}

impl Flight {
    pub fn riser(&self) -> f64 {
        (self.top - self.bottom) / self.count as f64
    }

    /// Where step `k`'s front edge is along the line, and its top.
    pub fn nosing(&self, k: usize) -> (f64, f64) {
        (self.fronts[k], self.bottom + self.riser() * (k + 1) as f64)
    }

    /// Where step `k`'s tread ends: the next step's front, or the head.
    pub fn back(&self, k: usize) -> f64 {
        self.fronts.get(k + 1).copied().unwrap_or(self.high)
    }
}

/// The flights of steps along `line` (the path's line, following the
/// ground), where `path` lays them ([`walked`]).
pub fn flights(path: &PathSettings, line: &[DVec3]) -> Vec<Flight> {
    if !walked(path) || line.len() < 2 {
        return Vec::new();
    }
    let along = alongs(line);
    let length = along[along.len() - 1];
    let height = |a: f64| height_at(line, &along, a);
    // Steep stretches, read every half unit.
    let step = 0.5;
    let count = (length / step).ceil() as usize;
    let mut steep: Vec<(f64, f64)> = Vec::new();
    for i in 0..=count {
        let a = (i as f64 * step).min(length);
        let (from, to) = ((a - READ_OVER).max(0.0), (a + READ_OVER).min(length));
        if to - from < 1e-6 {
            continue;
        }
        let grade = (height(to) - height(from)).abs() / (to - from);
        if grade <= STEEPEST_WALK {
            continue;
        }
        match steep.last_mut() {
            Some(last) if a - last.1 <= JOIN_WITHIN => last.1 = a,
            _ => steep.push((a, a)),
        }
    }
    let mut out = Vec::new();
    for (a, b) in steep {
        let (ya, yb) = (height(a), height(b));
        let count = ((yb - ya).abs() / RISER).round() as usize;
        if count < FEWEST {
            continue;
        }
        let (low, high, bottom, top) = if ya <= yb {
            (a, b, ya, yb)
        } else {
            (b, a, yb, ya)
        };
        // Each step's front where the ground reaches halfway up its riser,
        // so every tread lies across the slope half cut into it however
        // the slope eases (a hill steepest in its middle).
        let way = (high - low).signum();
        let riser = (top - bottom) / count as f64;
        let mut fronts = Vec::with_capacity(count);
        let mut at = low;
        for k in 0..count {
            let half_up = bottom + riser * (k as f64 + 0.5);
            let earliest = if k == 0 {
                low
            } else {
                at + way * SHORTEST_GOING
            };
            at = earliest;
            while (high - at) * way > 0.0 && height(at) < half_up {
                at += way * 0.05;
            }
            at = if (high - at) * way > 0.0 { at } else { high };
            fronts.push(at);
        }
        out.push(Flight {
            low,
            high,
            bottom,
            top,
            count,
            fronts,
        });
    }
    out
}

/// The steps `path` lays along `line` (its line, following the ground)
/// and the unseen slab they're walked on by.
pub(crate) fn pieces(path: &PathSettings, line: &[DVec3]) -> Vec<Piece> {
    let flights = flights(path, line);
    if flights.is_empty() {
        return Vec::new();
    }
    let along = alongs(line);
    let half = f64::from(path.width) / 2.0;
    let concrete = path.surface == Surface::Concrete;
    // The corners of a block across the path from along `a` to `b`, its
    // top `top` and its foot `foot` under the line there, `wide` each side.
    let block = |a: f64, b: f64, foot: f64, top: f64, wide: f64| {
        let end = |at: f64| {
            let (p, way) = crate::streetscape::at_along(line, at);
            let right = right_of(way);
            let y = height_at(line, &along, at);
            [
                DVec3::new(p.x, y - foot, p.z) - right * wide,
                DVec3::new(p.x, y - foot, p.z) + right * wide,
                DVec3::new(p.x, top, p.z) + right * wide,
                DVec3::new(p.x, top, p.z) - right * wide,
            ]
        };
        hexahedron([end(a), end(b)])
    };
    let (mut timbers, mut treads, mut ramp) = (Body::default(), Body::default(), Body::default());
    for flight in &flights {
        let way = (flight.high - flight.low).signum();
        for k in 0..flight.count {
            let (front, top) = flight.nosing(k);
            let back = flight.back(k);
            let going = back - front;
            if concrete {
                // A cast step, over the path's own surface.
                let top = top + f64::from(SURFACE_RISE);
                add(&mut treads, block(front, back, BURY, top, half));
            } else {
                let behind = front + way * TIMBER_ALONG.min(going.abs() / 2.0);
                add(
                    &mut timbers,
                    block(front, behind, BURY, top, half + TIMBER_PAST),
                );
                if (back - behind) * way > 0.0 {
                    add(
                        &mut treads,
                        block(behind, back, BURY, top - TREAD_UNDER, half),
                    );
                }
            }
        }
        // The unseen slab: from a going before the first step, on the
        // ground, up along their front edges and on to the head of the
        // flight, where the path goes on level.
        let rise = if concrete {
            f64::from(SURFACE_RISE)
        } else {
            0.0
        };
        // (Its foot on the line, where the ground is: the flight's foot is
        // where the path grows steep, already a little way up.)
        let first = flight.back(0) - flight.fronts[0];
        let foot = (flight.fronts[0] - first).clamp(0.0, along[along.len() - 1]);
        let mut nodes = vec![(foot, height_at(line, &along, foot) + rise)];
        nodes.extend((0..flight.count).map(|k| {
            let (a, top) = flight.nosing(k);
            (a, top + rise)
        }));
        // On along the last tread, level, to the head.
        nodes.push((flight.high, flight.top + rise));
        nodes.dedup_by(|b, a| (b.0 - a.0).abs() < 1e-6);
        for pair in nodes.windows(2) {
            let [(a, ya), (b, yb)] = [pair[0], pair[1]];
            let end = |at: f64, y: f64| {
                let (p, w) = crate::streetscape::at_along(line, at);
                let right = right_of(w);
                [
                    DVec3::new(p.x, y - RAMP, p.z) - right * half,
                    DVec3::new(p.x, y - RAMP, p.z) + right * half,
                    DVec3::new(p.x, y, p.z) + right * half,
                    DVec3::new(p.x, y, p.z) - right * half,
                ]
            };
            add(&mut ramp, hexahedron([end(a, ya), end(b, yb)]));
        }
    }
    let seen = |name, body, material, color, variant: &str| Piece {
        name,
        body,
        material,
        color,
        variant: variant.to_owned(),
        collides: false,
        shadow: true,
        retroreflection: 0.0,
    };
    let mut out = Vec::new();
    if concrete {
        out.push(seen("Steps", treads, Material::Concrete, CONCRETE, ""));
    } else {
        out.push(seen("StepTimbers", timbers, Material::Wood, TIMBER, ""));
        let (material, color, file) = crate::bare_paths::look(path);
        out.push(seen("StepTreads", treads, material, color, file));
    }
    out.push(Piece {
        name: RAMP_NAME,
        body: ramp,
        material: Material::Plastic,
        color: Color3::new(1.0, 1.0, 1.0),
        variant: String::new(),
        collides: true,
        shadow: false,
        retroreflection: 0.0,
    });
    out.retain(|p| !p.body.indices.is_empty());
    out
}

/// Units along `line`, seen from above, at each of its points.
fn alongs(line: &[DVec3]) -> Vec<f64> {
    let mut along = vec![0.0];
    for w in line.windows(2) {
        let d = DVec3::new(w[1].x - w[0].x, 0.0, w[1].z - w[0].z).length();
        along.push(along[along.len() - 1] + d);
    }
    along
}

/// `line`'s height `at` units along it (`along` its points').
fn height_at(line: &[DVec3], along: &[f64], at: f64) -> f64 {
    let i = along.partition_point(|&a| a < at).clamp(1, line.len() - 1);
    let (a, b) = (along[i - 1], along[i]);
    let t = if b - a > 1e-9 {
        ((at - a) / (b - a)).clamp(0.0, 1.0)
    } else {
        0.0
    };
    line[i - 1].y + (line[i].y - line[i - 1].y) * t
}
