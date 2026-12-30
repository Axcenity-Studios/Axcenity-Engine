//! The turf over a cliff's lip ([`crate::coast_rocks`]): where the soil
//! laid over a top rock runs out to its front, a strip of turf 20 to 40 cm
//! thick (grass on top, soil and roots under) rising out of the ground a
//! little back from the edge and hanging out over it in places, roots
//! hanging from where it does. Only its shape (polygons, world space);
//! drawing it is the caller's (`procedural::cliff_face::turf_models`). It
//! isn't walked on: the ground under it is.

use glam::Vec3;

use crate::coast_rocks::{BARE, CoastRock, RockPlace, hash, soil_edge};

/// Units between the turf's stations along the lip.
const STEP: f32 = 0.6;
/// How far back from the edge the turf rises out of the ground.
const BACK: f32 = 1.6;
/// Its thickness at the edge, in units (20 to 40 cm).
const THICK: [f32; 2] = [0.6, 1.15];
/// The most it hangs out over the edge, in units.
const MOST_OVERHANG: f32 = 0.9;
/// The soil's edge (`coast_rocks::soil_edge`) at most this far back from
/// the front for turf there; further back, the rock's top shows instead.
const TURF_EDGE: f32 = 0.9;

/// The turf's polygons, each counter-clockwise seen from outside.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct TurfLip {
    /// The grass on top.
    pub turf: Vec<Vec<Vec3>>,
    /// The soil: its front, under it, its ends and its roots.
    pub soil: Vec<Vec<Vec3>>,
}

/// One station along the lip: the edge's point and the turf's section
/// there (back in the ground, top front, front bottom, under).
#[derive(Clone, Copy)]
struct Station {
    edge: Vec3,
    section: [Vec3; 4],
    overhang: f32,
}

/// `points` as a polygon facing `toward` (flipped if it faces away).
fn facing(mut points: Vec<Vec3>, toward: Vec3) -> Vec<Vec3> {
    let mut n = Vec3::ZERO;
    for (i, &a) in points.iter().enumerate() {
        n += a.cross(points[(i + 1) % points.len()]);
    }
    if n.dot(toward) < 0.0 {
        points.reverse();
    }
    points
}

/// The turf over the lips of `rocks`' top rocks with soil. The same every
/// time for the same rocks.
pub fn turf_lip(rocks: &[CoastRock]) -> TurfLip {
    let mut out = TurfLip::default();
    let solid: Vec<&CoastRock> = rocks
        .iter()
        .filter(|r| {
            !matches!(
                r.place,
                RockPlace::Rubble | RockPlace::Talus | RockPlace::Scree
            )
        })
        .collect();
    for rock in rocks
        .iter()
        .filter(|r| r.place == RockPlace::Top && r.soil != BARE)
    {
        let f = Vec3::new(rock.facing.x, 0.0, rock.facing.y);
        let across = Vec3::new(-rock.facing.y, 0.0, rock.facing.x);
        let seed = rock.middle.x * 0.613 + rock.middle.z * 1.127 + rock.middle.y * 0.31;
        let mut strip: Vec<Station> = Vec::new();
        let count = (rock.size.x / STEP) as usize + 1;
        for i in 0..=count {
            let r = |salt: f32| hash(seed + i as f32 * 1.73 + salt, 6.1);
            let t = i as f32 * STEP - rock.size.x * 0.5;
            let side = rock.middle + across * t;
            let probe = |p: Vec3| Vec3::new(p.x, rock.top() - 0.3, p.z);
            let edge = (0..(rock.size.z * 4.0) as usize)
                .map(|k| side + f * (rock.size.z * 0.5 - k as f32 * 0.25))
                .find(|p| rock.holds(probe(*p)))
                .map(|p| Vec3::new(p.x, rock.soil, p.z));
            // A real edge, its soil reaching it: not under a taller
            // neighbour, nor with rock in front of it.
            let edge = edge.filter(|e| {
                soil_edge(e.x, e.z) <= TURF_EDGE
                    && !solid
                        .iter()
                        .any(|o| o.holds(*e + Vec3::Y * 0.4) || o.holds(probe(*e + f * 0.4)))
            });
            let Some(edge) = edge else {
                flush(&mut out, &mut strip, across);
                continue;
            };
            if strip
                .last()
                .is_some_and(|s| s.edge.distance(edge) > STEP * 2.0)
            {
                flush(&mut out, &mut strip, across);
            }
            let overhang = ((r(0.1) * 1.4 - 0.4) * MOST_OVERHANG).clamp(0.0, MOST_OVERHANG);
            let thick = THICK[0] + (THICK[1] - THICK[0]) * r(0.2);
            let ragged = (r(0.3) - 0.5) * 0.2;
            let y = rock.soil;
            let section = [
                edge - f * BACK + Vec3::Y * (y - 0.06 - edge.y),
                edge + f * (overhang + ragged) + Vec3::Y * (0.08 - overhang * 0.12),
                edge + f * (overhang + ragged * 0.5 - 0.1) - Vec3::Y * thick,
                edge - f * 0.4 - Vec3::Y * (thick * 0.7),
            ];
            strip.push(Station {
                edge,
                section,
                overhang,
            });
            // Roots hanging from under it where it hangs out.
            if overhang > 0.35 && r(0.4) < 0.6 {
                let from = section[2] - f * 0.05 + across * ((r(0.5) - 0.5) * STEP);
                let long = 0.4 + 1.4 * r(0.6);
                let to = from - Vec3::Y * long + f * (r(0.7) - 0.5) * 0.3;
                for side in [across, f] {
                    let w = side * 0.035;
                    let quad = vec![from - w, from + w, to + w * 0.3, to - w * 0.3];
                    let n = side.cross(Vec3::Y);
                    out.soil.push(facing(quad.clone(), n));
                    out.soil.push(facing(quad, -n));
                }
            }
        }
        flush(&mut out, &mut strip, across);
    }
    out
}

/// Adds the strip of turf through `strip`'s stations to `out` (its grass,
/// front, underside and ends) and empties it.
fn flush(out: &mut TurfLip, strip: &mut Vec<Station>, across: Vec3) {
    if strip.len() >= 2 {
        for pair in strip.windows(2) {
            let ([a0, b0, c0, d0], [a1, b1, c1, d1]) = (pair[0].section, pair[1].section);
            let out_dir = (b0 - a0).with_y(0.0).normalize_or(Vec3::X);
            out.turf.push(facing(vec![a0, a1, b1, b0], Vec3::Y));
            out.soil.push(facing(vec![b0, b1, c1, c0], out_dir));
            if pair[0].overhang + pair[1].overhang > 0.05 {
                out.soil.push(facing(vec![c0, c1, d1, d0], -Vec3::Y));
            }
        }
        let (first, last) = (strip[0].section, strip[strip.len() - 1].section);
        out.soil.push(facing(first.to_vec(), -across));
        out.soil.push(facing(last.to_vec(), across));
    }
    strip.clear();
}

#[cfg(test)]
mod tests {
    use super::*;
    use glam::Vec2;

    fn top(x: f32, soil: f32) -> CoastRock {
        CoastRock {
            place: RockPlace::Top,
            middle: Vec3::new(x, 10.0, 0.0),
            facing: Vec2::new(0.0, -1.0),
            turn: 0.0,
            lean: 0.0,
            roll: 0.0,
            size: Vec3::new(8.0, 20.0, 10.0),
            cuts: Vec::new(),
            soil,
            stone: 0,
        }
    }

    #[test]
    fn turf_lies_along_a_tops_front_and_none_over_a_bare_one() {
        let lip = turf_lip(&[top(0.0, 20.4)]);
        assert!(!lip.turf.is_empty() && !lip.soil.is_empty());
        // Its grass near the soil, at the front (Z -5), facing up.
        for poly in &lip.turf {
            for p in poly {
                assert!((p.y - 20.4).abs() < 0.5, "{p}");
                assert!(
                    p.z > -5.0 - MOST_OVERHANG - 0.2 && p.z < -5.0 + BACK + 0.2,
                    "{p}"
                );
            }
        }
        // Never lower than its thickness and the longest root under it.
        let lowest = lip
            .soil
            .iter()
            .flatten()
            .map(|p| p.y)
            .fold(f32::MAX, f32::min);
        assert!(lowest > 20.4 - THICK[1] - 1.9, "{lowest}");
        assert!(turf_lip(&[top(0.0, BARE)]).turf.is_empty());
    }
}
