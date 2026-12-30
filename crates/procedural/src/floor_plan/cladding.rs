//! Layered outside walls (world building, building list item 6): a
//! cladding layer (brick, siding, stone) on the outside faces of the
//! plan's walls, and a plinth under it at their foot, in their own
//! materials.
//!
//! The layers are part of the wall's thickness: each is a skin from its
//! thickness in from the wall's outer face to just proud of it, so the
//! wall stays as thick as the plan says, frames and ledges still stand
//! out of it, and a cut through the wall (a cutaway view, a wall's end)
//! shows the layers. They run round the plan's outside (its outlines'
//! outer faces), cut round doors and windows a little wider than their
//! holes so the hole's sides stay the wall's own, and run on round the
//! house's outside corners to close them. Each wall makes the layers on
//! its own outer faces.

use super::finish::{Face, faces};
use super::wall_sides::{self, lined_up_on_face};
use super::*;

/// Units a layer stands proud of the wall's face, covering it.
pub(super) const PROUD: f32 = 0.01;
/// Units a plinth stands proud of the wall's face, out past the cladding.
const PLINTH_PROUD: f32 = 0.06;
/// Units a layer stops short of a hole's sides, sill and head, so the
/// hole's sides are the wall's own and nothing shimmers there.
pub(super) const SHORT: f32 = 0.005;
/// How far under the wall's top a skin stops (3.5 mm): its top in the wall
/// top's plane would flicker against it.
pub(super) const TOP_LIP: f32 = 0.01;

/// A layer on the outside of the plan's walls.
#[derive(Clone, Debug, PartialEq)]
pub struct Layer {
    pub material: Material,
    /// A material file it's drawn with instead, if any.
    pub variant: Option<String>,
    pub color: Color3,
    /// Units of the wall's thickness it takes.
    pub thickness: f32,
}

/// The plan's outlines' outer faces, going round with the outside on
/// their left (clockwise on the plan): each outline edge moved out by
/// half the thickness of the wall along it.
fn outer_faces(plan: &Plan, layout: &Layout) -> Vec<Vec<Vec2>> {
    layout
        .outlines(plan)
        .into_iter()
        .filter(|outline| outline.len() >= 3)
        .map(|outline| {
            let mut out = wall_faces(plan, &outline, true);
            out.reverse();
            out
        })
        .collect()
}

/// `outline` (anticlockwise: a building's outline, or a space the walls
/// close) with each edge moved off its wall's middle line by half that
/// wall's own thickness: out of the building (`outward`), or into the
/// space. Running straight on into a wall of another thickness, the face
/// steps square there: one face down the thicker wall's end.
pub(crate) fn wall_faces(plan: &Plan, outline: &[Vec2], outward: bool) -> Vec<Vec2> {
    let n = outline.len();
    // Half the thickness of the wall under edge `i`.
    let half = |i: usize| {
        let (a, b) = (outline[i], outline[(i + 1) % n]);
        let middle = (a + b) / 2.0;
        plan.walls
            .iter()
            .find(|wall| {
                let d = wall.direction();
                let along = (middle - wall.start).dot(d);
                along > -0.01
                    && along < wall.length() + 0.01
                    && (middle - wall.start).perp_dot(d).abs() < 0.01
            })
            .map_or(plan.settings.wall_thickness, |wall| wall.thickness)
            / 2.0
    };
    // Anticlockwise, the inside is each edge's left: out is its right.
    // Each corner moves against `normal` (`roofs::velocity`).
    let side = if outward { 1.0 } else { -1.0 };
    let normal = |i: usize| {
        (outline[(i + 1) % n] - outline[i])
            .normalize_or_zero()
            .perp()
            * side
    };
    (0..n)
        .flat_map(|k| {
            let before = (k + n - 1) % n;
            let (a, b) = ((normal(before), half(before)), (normal(k), half(k)));
            if a.0.perp_dot(b.0).abs() < 1e-4 && a.0.dot(b.0) > 0.0 && (a.1 - b.1).abs() > 1e-3 {
                // A step, where the thicker ends: at the corner, or past a
                // T-junction's stem there (`floor_plan::tee_stem`).
                let at = outline[k];
                let thin = if b.1 < a.1 {
                    outline[(k + 1) % n] - at
                } else {
                    outline[before] - at
                }
                .normalize_or_zero();
                let foot = match tee(plan, at) {
                    Some(tee) => at + thin * tee.past,
                    None => at,
                };
                vec![foot - a.0 * a.1, foot - b.0 * b.1]
            } else if let Some(tee) = tee(plan, outline[k]).filter(|tee| {
                let way = |p: Vec2| (p - outline[k]).normalize_or_zero();
                let (x, y) = (way(outline[before]), way(outline[(k + 1) % n]));
                (x.dot(tee.thin) > 0.999 && y.dot(tee.stem) > 0.999)
                    || (y.dot(tee.thin) > 0.999 && x.dot(tee.stem) > 0.999)
            }) {
                // Between the thinner of a T-junction's two walls running
                // on through it and its stem: the thicker one's end past
                // the stem, stepping down to the thinner one.
                let at = outline[k];
                let foot = at + tee.thin * tee.past;
                let across = tee.thin.perp() * tee.thin.perp().dot(tee.stem).signum();
                let along = |p: Vec2| (p - at).dot(tee.thin);
                let corner = if along(tee.corners[0]) > along(tee.corners[1]) {
                    tee.corners[0]
                } else {
                    tee.corners[1]
                };
                let mut points = vec![
                    foot + across * tee.halves.0,
                    foot + across * tee.halves.1,
                    corner,
                ];
                let way = (outline[before] - at).normalize_or_zero();
                if way.dot(tee.stem) > 0.999 {
                    points.reverse();
                }
                points
            } else {
                vec![outline[k] - roofs::velocity(a, b)]
            }
        })
        .collect()
}

/// A T-junction at a corner of the plan whose two walls running on through
/// it differ in thickness (`floor_plan::tee_stem`).
struct Tee {
    /// The way the thinner one and the stem run away from it.
    thin: Vec2,
    stem: Vec2,
    /// Half the thinner one's thickness and half the thicker one's.
    halves: (f32, f32),
    /// The stem's corners against the thicker one.
    corners: [Vec2; 2],
    /// How far along `thin` the thicker one runs on past it.
    past: f32,
}

/// The T-junction at `at` whose two walls running on through it differ in
/// thickness, if there's one there.
fn tee(plan: &Plan, at: Vec2) -> Option<Tee> {
    let ends: Vec<(Vec2, f32)> = plan
        .walls
        .iter()
        .filter_map(|wall| {
            let d = wall.direction();
            let half = wall.thickness / 2.0;
            if wall.start.distance(at) <= JOIN {
                Some((d, half))
            } else if wall.end.distance(at) <= JOIN {
                Some((-d, half))
            } else {
                None
            }
        })
        .collect();
    let [x, y, z] = ends.as_slice() else {
        return None;
    };
    let [(a, a_half), (b, b_half), (stem, stem_half)] = [[*x, *y, *z], [*y, *z, *x], [*z, *x, *y]]
        .into_iter()
        .find(|[a, b, c]| a.0.dot(b.0) < -0.999 && c.0.dot(a.0).abs() < 0.99)?;
    if (a_half - b_half).abs() < 1e-4 {
        return None;
    }
    let (thin, halves) = if a_half < b_half {
        (a, (a_half, b_half))
    } else {
        (b, (b_half, a_half))
    };
    let (corners, past) = tee_stem(at, (thin, halves.0, halves.1), (stem, stem_half));
    Some(Tee {
        thin,
        stem,
        halves,
        corners,
        past,
    })
}

/// How a skin ends at one of its face's corners (`skin_ends`): `cut`
/// short of the corner up to `height`, and `above` short of it over that.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct SkinEnd {
    pub cut: f32,
    pub height: f32,
    pub above: f32,
    // Angled corners:
    /// Up to `height` it meets the next face's skin on the line halving
    /// an angled inside corner (`skin`), from the corner itself.
    pub mitre: bool,
    /// Over `high` it stops `higher` short instead (a T-junction's stem
    /// over the wall it stands on, its skin running on over a lower one
    /// beside that).
    pub high: f32,
    pub higher: f32,
}

impl SkinEnd {
    /// Right to the corner, all the way up.
    pub(super) const CORNER: SkinEnd = SkinEnd {
        cut: 0.0,
        height: f32::INFINITY,
        above: 0.0,
        mitre: false,
        high: f32::INFINITY,
        higher: 0.0,
    };

    /// How far short of the corner it stops at `y` up.
    pub(super) fn at(self, y: f32) -> f32 {
        if y >= self.high - 1e-4 {
            self.higher
        } else if y >= self.height - 1e-4 {
            self.above
        } else {
            self.cut
        }
    }
}

/// An end of a wall that shows over what's beyond it: where it ends
/// square at a joint beside lower walls (round a corner, running on
/// straight, or as the stem of a T-junction), its end face shows above
/// them. An end cap covers it there, and its face skins run on to it
/// (`skin_ends`): on the building's outline one cap of its outside layer
/// (`end_caps`), inside one half per room in that room's finish
/// (`wall_sides`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct OpenEnd {
    /// Along the wall, where it ends.
    pub at: f32,
    /// Which way is out of it along the wall: -1 at its start, 1 at its
    /// end.
    pub out: f32,
    /// What the cap covers across the wall (along its direction's
    /// `perp`), past the skins on its faces.
    pub across: (f32, f32),
    /// From how high (over the lower walls, or their skins) to how high.
    pub low: f32,
    pub top: f32,
    /// How far along the wall from `at` its faces' corners there can be:
    /// the lower wall's thickness.
    pub reach: f32,
    /// On the building's outline: capped in its outside layer.
    pub outside: bool,
}

/// The ends of the wall at `index` that show over what's beyond them
/// ([`OpenEnd`]); on the outline only where it has an outside layer.
pub(super) fn open_ends(plan: &Plan, layout: &Layout, index: usize) -> Vec<OpenEnd> {
    let wall = &plan.walls[index];
    let d = wall.direction();
    let t = wall.thickness;
    let outlines = layout.outlines(plan);
    let on_outline = |p: Vec2| outlines.iter().flatten().any(|q| q.distance(p) < 1e-3);
    let layered = outside_layer(plan, index).is_some();
    let mut out = Vec::new();
    for (i, segment) in layout.segments.iter().enumerate() {
        if segment.wall != index {
            continue;
        }
        let (core_from, core_to, butt) = core_span(plan, layout, segment);
        for (k, (&node, &butt)) in segment.nodes.iter().zip(&butt).enumerate() {
            let p = layout.nodes[node];
            let outside = on_outline(p);
            if outside && !layered {
                continue;
            }
            // The other walls there, each with the way it runs away from
            // the corner, its top and thickness.
            let others: Vec<(Vec2, f32, f32)> = layout
                .segments
                .iter()
                .enumerate()
                .filter(|(j, other)| *j != i && other.nodes.contains(&node))
                .map(|(_, other)| {
                    let wall = &plan.walls[other.wall];
                    let away = wall.direction() * if other.nodes[0] == node { 1.0 } else { -1.0 };
                    let top = wall.top_at((p - wall.start).dot(wall.direction()));
                    (away, top, wall.thickness)
                })
                .collect();
            let (s, at, node_at) = if k == 0 {
                (-1.0, core_from, segment.from)
            } else {
                (1.0, core_to, segment.to)
            };
            let full = (-t / 2.0 - PROUD, t / 2.0 + PROUD);
            let ahead = d * s;
            let (across, low, reach) = match *others.as_slice() {
                // Running on straight: over the lower wall's end, or the
                // whole end with the skins' corners where it's as thick.
                [(away, top, other_t)] if away.dot(ahead) > 0.99 => {
                    let across = if t > other_t + 1e-3 {
                        (-other_t / 2.0, other_t / 2.0)
                    } else {
                        full
                    };
                    (across, top, 0.0)
                }
                // Round a square corner: running on through it, its end
                // lies in the plane of the lower wall's far face, under
                // that face's skin; else it stops against the lower wall.
                [(away, top, other_t)] if away.dot(d).abs() < 0.01 && butt => {
                    let through = s * (at - node_at) > 0.0;
                    (full, if through { top - TOP_LIP } else { top }, other_t)
                }
                // A T-junction's stem, against the side of the wall the
                // other two make (as thick as each other: `Layout::mitre`
                // runs them on square through it, with no hub).
                // Where those two differ in thickness, it stands on the
                // thicker one's side alone, which runs on past it.
                [(a, top_a, a_t), (b, top_b, b_t)]
                    if a.dot(b) < -0.999 && a.dot(d).abs() < 0.01 =>
                {
                    let even = (a_t - b_t).abs() < 1e-3;
                    let low = if even {
                        top_a.min(top_b)
                    } else if a_t > b_t {
                        top_a
                    } else {
                        top_b
                    };
                    // On the joint of two of other heights, not out over
                    // its face on the side of one as high: that face's
                    // skin runs on into the corner there.
                    let (mut from, mut to) = full;
                    for (way, top) in [(a, top_a), (b, top_b)].into_iter().filter(|_| even) {
                        if top >= wall.top_at(at) - TOP_LIP - 0.01 {
                            if way.dot(d.perp()) > 0.0 {
                                to = t / 2.0;
                            } else {
                                from = -t / 2.0;
                            }
                        }
                    }
                    ((from, to), low, a_t.max(b_t))
                }
                // A stem at an angle: over the lower wall its wedge stops
                // and it ends square, its longer face's corner further on
                // (`floor_plan::mitre_top`).
                [(a, top_a, a_t), (b, top_b, b_t)] if a.dot(b) < -0.999 => {
                    let Some(low) = mitre_top(plan, layout, segment, k) else {
                        continue;
                    };
                    let (x, y) = if k == 0 {
                        (segment.start_a, segment.start_b)
                    } else {
                        (segment.end_a, segment.end_b)
                    };
                    // Not out over its face on the side of one as high:
                    // that face's skin runs on to its corner there.
                    let (mut from, mut to) = full;
                    for (way, top) in [(a, top_a), (b, top_b)] {
                        if top >= wall.top_at(at) - TOP_LIP - 0.01 {
                            if way.dot(d.perp()) > 0.0 {
                                to = t / 2.0;
                            } else {
                                from = -t / 2.0;
                            }
                        }
                    }
                    ((from, to), low, (x - y).abs() + a_t.max(b_t))
                }
                // Running on through a T-junction, beside the stem: over the
                // wall running on from it, as running on straight.
                [(a, top_a, a_t), (b, top_b, b_t)]
                    if a.dot(ahead) > 0.99 || b.dot(ahead) > 0.99 =>
                {
                    let (top, other_t, (stem, stem_top, stem_t)) = if a.dot(ahead) > 0.99 {
                        (top_a, a_t, (b, top_b, b_t))
                    } else {
                        (top_b, b_t, (a, top_a, a_t))
                    };
                    // Reaching to the corner of the stem's face on its
                    // face, where a stem leaning over the wall running on
                    // has it past the end.
                    let (cos, sin) = (stem.dot(ahead), stem.perp_dot(ahead).abs());
                    let reach = ((t / 2.0 * cos - stem_t / 2.0) / sin.max(1e-3)).max(0.0);
                    let (mut from, mut to) = if t > other_t + 1e-3 {
                        (-other_t / 2.0, other_t / 2.0)
                    } else {
                        full
                    };
                    // Not out over the face on the stem's side where the
                    // stem stands as high: its skin runs on past the end
                    // to the stem.
                    if stem_top >= wall.top_at(at) - TOP_LIP - 0.01 {
                        if stem.dot(d.perp()) > 0.0 {
                            to = to.min(t / 2.0);
                        } else {
                            from = from.max(-t / 2.0);
                        }
                    }
                    ((from, to), top, reach)
                }
                // Mitred round a corner to a lower wall: over it the wall
                // ends square at its straight middle's end, its longer
                // face's corner further on (`floor_plan::mitre_top`).
                [(_, top, _)] if mitre_top(plan, layout, segment, k).is_some() => {
                    let (a, b) = if k == 0 {
                        (segment.start_a, segment.start_b)
                    } else {
                        (segment.end_a, segment.end_b)
                    };
                    (full, top, (a - b).abs())
                }
                _ => continue,
            };
            let top = wall.top_at(at) - TOP_LIP;
            if top > low + 0.01 {
                out.push(OpenEnd {
                    at,
                    out: s,
                    across,
                    low,
                    top,
                    reach,
                    outside,
                });
            }
        }
    }
    out
}

/// How the skins of one kind (a cladding, a plinth, a room's finish) on
/// `faces` (an outline's, in order round it) end at the two corners of
/// `faces[k]`, standing `far` out of their faces, `cover` being how high
/// that kind's skin on a face reaches at a corner of it (`None`: it has
/// none).
///
/// Where the wall behind a face ends square at one of its corners
/// (`floor_plan::square_ends`), the skin's end would lie in the plane of
/// the wall's own end face and flicker against it wherever that end shows
/// (z-fighting): above a lower wall meeting it, beside a thinner wall
/// running on from it, where the next wall has no skin. So there:
/// - at an inside corner it stops `far` short, against the next face's
///   skin, which runs into the corner (where neither wall ends square
///   there, the face ending at the corner stops short, so the two skins
///   never overlap);
/// - at an outside corner the next face's skin covers the wall's end as
///   high as it reaches; over that the skin stops `SHORT` of the end,
///   which shows the wall's own.
///
/// Where the end shows over a lower wall and an end cap covers it there
/// (`open_ends`), the skin runs on right to the end over the lower wall,
/// the cap reaching round its corner. Running on straight into the next
/// face, the two skins just meet.
pub(super) fn skin_ends(
    plan: &Plan,
    layout: &Layout,
    faces: &[Face],
    k: usize,
    far: f32,
    cover: &dyn Fn(&Face, Vec2) -> Option<f32>,
) -> (SkinEnd, SkinEnd) {
    let face = &faces[k];
    // (Or where a hub's side square to the wall runs from the corner: its
    // end lies in the plane of that side, which shows over a lower wall
    // beside it.)
    let flush = |face: &Face, corner: Vec2| {
        face.wall.is_some_and(|index| {
            let wall = &plan.walls[index];
            let along = (corner - wall.start).dot(wall.direction());
            square_ends(plan, layout, index)
                .into_iter()
                .any(|end| (end - along).abs() < 2e-3)
                || layout.hubs.iter().any(|hub| {
                    let count = hub.corners.len();
                    (0..count).any(|k| {
                        let (p, q) = (hub.corners[k], hub.corners[(k + 1) % count]);
                        (p.distance(corner) < 2e-3 || q.distance(corner) < 2e-3)
                            && (q - p).normalize_or_zero().dot(wall.direction()).abs() < 1e-2
                    })
                })
        })
    };
    // The end of the face's wall near `corner` an end cap covers above
    // its `low` (`open_ends`), and how far along its wall the corner is.
    let open = face
        .wall
        .map(|index| open_ends(plan, layout, index))
        .unwrap_or_default();
    let cap_at = |corner: Vec2| {
        let wall = &plan.walls[face.wall?];
        let along = (corner - wall.start).dot(wall.direction());
        // (The nearest: a sharp T-junction's cap at the wall's other end
        // reaches far along it.)
        open.iter()
            .filter(|end| (end.at - along).abs() <= end.reach + 2e-3)
            .min_by(|x, y| (x.at - along).abs().total_cmp(&(y.at - along).abs()))
            .map(|end| (*end, along))
    };
    let end = |corner: Vec2, reflex: bool, next: Option<&Face>, last: bool| {
        // Running on straight into the next face's skin: the two meet.
        let straight = next.is_some_and(|next| {
            let (u, v) = (
                (face.b - face.a).normalize_or_zero(),
                (next.b - next.a).normalize_or_zero(),
            );
            u.perp_dot(v).abs() < 1e-4 && u.dot(v) > 0.0
        });
        let flush_here = flush(face, corner);
        let cap = cap_at(corner);
        // Where the face's wall ends short of the corner over a cap's
        // foot (a T-junction's stem on the thicker of two): from how high,
        // and how far short.
        let stops_short = cap
            .filter(|(cap, along)| (along - cap.at) * cap.out > 1e-3)
            // (Just under the cap's foot, which lies in the plane of the
            // top of the wall under it.)
            .map(|(cap, along)| (cap.low - TOP_LIP, (along - cap.at).abs()));
        if straight {
            // Over the next wall's top, where its end ends here, its end
            // face shows: there an end cap covers it, else the skin stops
            // `SHORT` of it.
            let next_top = next.and_then(|next| {
                let wall = &plan.walls[next.wall?];
                Some(wall.top_at((corner - wall.start).dot(wall.direction())))
            });
            return match next_top {
                Some(height) if flush_here => SkinEnd {
                    cut: 0.0,
                    height,
                    above: if cap.is_some() { 0.0 } else { SHORT },
                    mitre: false,
                    ..SkinEnd::CORNER
                },
                _ => SkinEnd::CORNER,
            };
        }
        // Into an inside corner at an angle (neither straight nor
        // square): up to the next face's skin the two meet on the line
        // halving the corner (`SkinEnd::mitre`); over it this one runs on
        // to the corner, or to its wall's end where that ends square short
        // of it (over a lower wall: `floor_plan::mitre_top`), its cap
        // there; flush with a square end and no cap, `SHORT` of it.
        let angled = next.is_some_and(|next| {
            let (u, v) = (
                (face.b - face.a).normalize_or_zero(),
                (next.b - next.a).normalize_or_zero(),
            );
            u.perp_dot(v).abs() > 1e-4 && u.dot(v).abs() > 1e-4
        });
        if !reflex && angled {
            let below = next.and_then(|next| cover(next, corner));
            // Past a lower stem at an angle, on over it to its middle.
            if let Some((_, run, on)) = next
                .filter(|_| !flush_here)
                .and_then(|next| run_on(plan, layout, face, next, corner))
            {
                let (high, higher) = stops_short.unwrap_or(on);
                return SkinEnd {
                    cut: 0.0,
                    height: below.unwrap_or(f32::NEG_INFINITY),
                    above: -run,
                    mitre: below.is_some(),
                    high,
                    higher,
                };
            }
            return SkinEnd {
                cut: 0.0,
                height: below.unwrap_or(f32::NEG_INFINITY),
                above: match cap {
                    // Its wall ends square short of the corner there: the
                    // skin stops at that end, where the cap is.
                    Some((cap, along)) if (along - cap.at) * cap.out > 1e-3 => {
                        (along - cap.at).abs()
                    }
                    Some(_) => 0.0,
                    None if flush_here => SHORT,
                    None => 0.0,
                },
                mitre: below.is_some(),
                // Where its wall ends short of the corner over a lower
                // wall beside a stem, from over that it stops at the end.
                high: stops_short.map_or(f32::INFINITY, |(high, _)| high),
                higher: stops_short.map_or(0.0, |(_, higher)| higher),
            };
        }
        if !reflex {
            let next_flush = next.is_some_and(|next| flush(next, corner));
            let next_skin = next.is_some_and(|next| cover(next, corner).is_some());
            // Both flush (a step across a wall's end into a thinner
            // one): one stops, against the other's skin, or a notch would
            // show both end planes.
            let stops = if flush_here && next_flush {
                last && next_skin
            } else {
                flush_here || (last && !next_flush && next_skin)
            };
            let cut = if stops { far } else { 0.0 };
            // Running on past a lower wall stopping against this face: over
            // it, on across its end.
            if let Some((height, run, on)) = next
                .filter(|_| !flush_here)
                .and_then(|next| run_on(plan, layout, face, next, corner))
            {
                let (high, higher) = stops_short.unwrap_or(on);
                return SkinEnd {
                    cut,
                    height,
                    above: -run,
                    mitre: false,
                    high,
                    higher,
                };
            }
            // Over the lower wall it stops against, an end cap closes it:
            // where its wall ends short of the corner there (a T-junction's
            // stem standing on the thicker of two), the skin stops at that
            // end, where the cap is.
            match cap {
                Some((cap, along)) if (along - cap.at) * cap.out > 1e-3 => SkinEnd {
                    cut,
                    // (Just under the cap's foot, in the plane of the top
                    // of the wall under it.)
                    height: cap.low - TOP_LIP,
                    above: (along - cap.at).abs(),
                    mitre: false,
                    ..SkinEnd::CORNER
                },
                Some((cap, _)) => SkinEnd {
                    cut,
                    height: cap.low,
                    above: 0.0,
                    mitre: false,
                    ..SkinEnd::CORNER
                },
                // Right to the corner, flush with its wall's end: over
                // the next wall, with no cap, it stops `SHORT` of it.
                None if flush_here && cut == 0.0 => SkinEnd {
                    cut,
                    height: next
                        .and_then(|next| {
                            let wall = &plan.walls[next.wall?];
                            Some(wall.top_at((corner - wall.start).dot(wall.direction())))
                        })
                        .unwrap_or(f32::INFINITY),
                    above: SHORT,
                    mitre: false,
                    ..SkinEnd::CORNER
                },
                None => SkinEnd {
                    cut,
                    height: f32::INFINITY,
                    above: cut,
                    mitre: false,
                    ..SkinEnd::CORNER
                },
            }
        } else if flush_here {
            let below = next.and_then(|next| cover(next, corner));
            match cap {
                // Right to the end where the next face's skin or the end
                // cap covers the wall's end, `SHORT` of it between.
                Some((cap, _)) => SkinEnd {
                    cut: if below.is_some() { 0.0 } else { SHORT },
                    height: cap.low,
                    above: 0.0,
                    mitre: false,
                    ..SkinEnd::CORNER
                },
                None => SkinEnd {
                    cut: 0.0,
                    height: below.unwrap_or(f32::NEG_INFINITY),
                    above: SHORT,
                    mitre: false,
                    ..SkinEnd::CORNER
                },
            }
        } else {
            // Round an outside corner the skin's end lies in the plane of
            // the next face: where that has no skin to cover it, it stops
            // `SHORT` of it.
            let bare = next.is_some_and(|next| cover(next, corner).is_none());
            let cut = if bare { SHORT } else { 0.0 };
            match cap {
                // A wall ending against a lower one's side: over it, the
                // skin stops at the wall's end, where its cap is (from
                // just under the lower wall's top, whose top face its
                // own would lie in).
                Some((cap, along)) if (along - cap.at) * cap.out > 1e-3 => SkinEnd {
                    cut,
                    height: cap.low - TOP_LIP,
                    above: (along - cap.at).abs(),
                    mitre: false,
                    ..SkinEnd::CORNER
                },
                _ => SkinEnd {
                    cut,
                    height: f32::INFINITY,
                    above: cut,
                    mitre: false,
                    ..SkinEnd::CORNER
                },
            }
        }
    };
    let before = faces.iter().find(|f| f.b.distance(face.a) < 1e-3);
    let after = faces.iter().find(|f| f.a.distance(face.b) < 1e-3);
    (
        end(face.a, face.reflex.0, before, false),
        end(face.b, face.reflex.1, after, true),
    )
}

/// No other run on higher up (`run_on`).
const NO_HIGHER: (f32, f32) = (f32::INFINITY, 0.0);

/// Where the wall behind `next` ends square at `corner` against the side
/// of the wall behind `face`, lower than it: how high that end reaches,
/// and how far past the corner `face`'s skin runs on over it: to the
/// middle of the lower wall (a T-junction's stem, the next room's skin
/// running on from the other side), or to the end of `face`'s wall where
/// it ends over the lower wall (running on through a corner, its end
/// cap there). With, from how high, how far past the corner it runs on
/// over that (`SkinEnd::high`, `higher`; `NO_HIGHER`: the same).
fn run_on(
    plan: &Plan,
    layout: &Layout,
    face: &Face,
    next: &Face,
    corner: Vec2,
) -> Option<(f32, f32, (f32, f32))> {
    let (index, other) = (face.wall?, next.wall?);
    let (wall, lower) = (&plan.walls[index], &plan.walls[other]);
    // Not up a sloping top, which `sloped_top` lays face by face.
    if wall.rise.abs() > 1e-4 {
        return None;
    }
    let (d, dn) = (wall.direction(), lower.direction());
    let along = (corner - wall.start).dot(d);
    // Run on to `to`, but `SHORT` of it where that's the wall's own end
    // with no cap, whose end face the skin's would lie in.
    let settle = |to: f32| {
        let bare_end = square_ends(plan, layout, index)
            .into_iter()
            .any(|end| (end - to).abs() < 2e-3)
            && !open_ends(plan, layout, index)
                .iter()
                .any(|open| (open.at - to).abs() < 2e-3);
        if bare_end {
            to - SHORT * (to - along).signum()
        } else {
            to
        }
    };
    if d.dot(dn).abs() > 0.99 {
        return None;
    }
    if d.dot(dn).abs() > 0.01 {
        // A T-junction's stem at an angle, against this face: on to where
        // its middle line meets the face.
        let reach = 4.0 * wall.thickness.max(lower.thickness);
        let node = (0..layout.nodes.len()).find(|&n| {
            let at = |w: Option<usize>| {
                layout
                    .segments
                    .iter()
                    .filter(|s| w.is_none_or(|w| s.wall == w) && s.nodes.contains(&n))
                    .count()
            };
            at(None) == 3
                && at(Some(other)) == 1
                && at(Some(index)) >= 1
                && layout.nodes[n].distance(corner) < reach
        })?;
        let at = layout.nodes[node];
        let height = lower.top_at((at - lower.start).dot(dn));
        if height > wall.top_at(along) - TOP_LIP - 0.01 {
            return None;
        }
        let u = (face.b - face.a).normalize_or_zero();
        let middle = (at + dn * ((face.a - at).perp_dot(u) / dn.perp_dot(u)) - wall.start).dot(d);
        // Or on to its own end near the middle, under the stem (its cap
        // there), where the wall running on from it is lower: past the
        // middle, or short of it where the stem leans away.
        let past = middle - along;
        let capped = |end: &f32| {
            open_ends(plan, layout, index)
                .iter()
                .any(|open| (open.at - end).abs() < 2e-3)
        };
        let ends = square_ends(plan, layout, index);
        // A taller wall running on from this one there comes back to
        // the joint between them (its cap), and so this one stops there.
        // (Where they differ in thickness, the thicker runs on past the
        // stem, the joint short of it.)
        let taller_on = layout.segments.iter().any(|s| {
            let on = &plan.walls[s.wall];
            s.nodes.contains(&node)
                && s.wall != index
                && on.direction().dot(d).abs() > 0.999
                && (on.thickness - wall.thickness).abs() < 1e-3
                && on.top_at((at - on.start).dot(on.direction())) > wall.top_at(along) + 0.01
        });
        let joint = (at - wall.start).dot(d);
        let own_end = ends.iter().copied().find(|end| {
            let into = (end - along) * past.signum();
            into > 1e-3 && into < past.abs() - 1e-3 && capped(end)
        });
        // Where it ends at the joint with a lower wall as thick running on
        // from it, over the stem that one's face shows too: on over it to
        // the middle, up to under its top; over that, to its own end (its
        // cap).
        let lower_on = own_end.and_then(|end| {
            let top = layout
                .segments
                .iter()
                .filter(|s| s.nodes.contains(&node) && s.wall != index && s.wall != other)
                .map(|s| &plan.walls[s.wall])
                .find(|on| {
                    on.direction().dot(d).abs() > 0.999
                        && (on.thickness - wall.thickness).abs() < 1e-3
                })
                .map(|on| on.top_at((at - on.start).dot(on.direction())))?;
            (top > height + TOP_LIP + 0.01).then_some((top - TOP_LIP, -(end - along).abs()))
        });
        if let Some(above) = lower_on {
            return Some((height, (settle(middle) - along).abs(), above));
        }
        let short = own_end.or_else(|| {
            let into = (joint - along) * past.signum();
            (taller_on && into > 1e-3 && into < past.abs() - 1e-3).then_some(joint)
        });
        let to = short
            .or_else(|| {
                ends.iter().copied().find(|end| {
                    let beyond = (end - middle) * past.signum();
                    beyond > 1e-3 && beyond <= past.abs() + 2e-3 && capped(end)
                })
            })
            .unwrap_or(middle);
        return Some((height, (settle(to) - along).abs(), NO_HIGHER));
    }
    let lower_at = (corner - lower.start).dot(dn);
    let end = square_ends(plan, layout, other)
        .into_iter()
        .find(|end| (end - lower_at).abs() < 2e-3)?;
    let height = lower.top_at(end);
    if height > wall.top_at(along) - TOP_LIP - 0.01 {
        return None;
    }
    let middle = (lower.start + dn * end - wall.start).dot(d);
    let to = match square_ends(plan, layout, index).into_iter().find(|end| {
        // Past the lower wall's middle: where it meets the lower
        // wall's middle it runs on through the joint.
        (end - middle).abs() > 1e-3 && (end - middle).abs() <= lower.thickness / 2.0 + 2e-3
    }) {
        // Only with a cap on that end, which its end face would show
        // beside.
        Some(end) => open_ends(plan, layout, index)
            .iter()
            .find(|open| (open.at - end).abs() < 2e-3)
            .map(|_| end)?,
        None => middle,
    };
    Some((height, (settle(to) - along).abs(), NO_HIGHER))
}

/// A skin over `face` (the outside on its left), from `near` (negative:
/// in behind the face) to `far` out of it, from `bottom` to `top` up,
/// cut round the holes in it that reach into that height; `round_trim`
/// cuts it round a door's casing too (the casing's reach past the hole's
/// sides and head), for a skin standing prouder than the casing's foot. `ends`
/// says how it ends at the face's corners (`skin_ends`).
pub(super) fn skin(
    face: &Face,
    name: &'static str,
    (bottom, top): (f32, f32),
    (near, far): (f32, f32),
    round_trim: bool,
    ends: (SkinEnd, SkinEnd),
    look: &Look,
) -> Vec<Block> {
    let length = face.a.distance(face.b);
    let d = (face.b - face.a) / length;
    let normal = d.perp();
    // Each face's skin stops at its corners. At an outside corner (reflex
    // for the outside on the left) the face starting there closes the
    // square left between the two skins' proud layers with a post, so no
    // two skins overlap: overlapping, the ends and tops of one lay in the
    // same planes as the other's face and top and flickered (z-fighting).
    let (start, end) = (0.0, length);
    let mut out = Vec::new();
    // The post goes only as high as the skin runs right to the corner.
    let post_top = if ends.0.cut == 0.0 {
        top.min(ends.0.height)
    } else {
        bottom
    };
    if face.reflex.0 && far > 0.0 && post_top - bottom >= 0.01 {
        let before = face.beside.0;
        if before.dot(d).abs() < 1e-4 {
            let middle = face.a + d * (-far / 2.0) + normal * (far / 2.0);
            out.push(Block {
                name,
                center: Vec3::new(middle.x, (bottom + post_top) / 2.0, middle.y),
                rotation: turn(d),
                size: Vec3::new(far, post_top - bottom, far),
                look: look.clone(),
            });
        } else {
            // Round a corner at another angle the space between the two
            // skins' proud layers is a kite, from the corner out to where
            // their faces meet.
            let (p, q) = (face.a + before.perp() * far, face.a + normal * far);
            let cross = before.perp_dot(d);
            if cross.abs() > 1e-4 {
                let meet = p + before * ((q - p).perp_dot(d) / cross);
                for corners in [[face.a, p, meet], [face.a, meet, q]] {
                    out.extend(super::prism(name, corners, (bottom, post_top), look));
                }
            }
        }
    }
    // How far short of a sharp outside corner (turning more than square)
    // the part in behind the face stops, on the line halving the corner.
    let short = |reflex: bool, cos: f32| {
        if !reflex || near >= 0.0 || cos >= -1e-4 {
            return 0.0;
        }
        (-near * (cos.clamp(-1.0, 1.0).acos() / 2.0).tan()).min(length)
    };
    let behind = (
        short(face.reflex.0, face.beside.0.dot(d)),
        short(face.reflex.1, face.beside.1.dot(d)),
    );
    let mut piece = |from: f32, to: f32, low: f32, high: f32| {
        // A piece at a corner ends there as `ends` says, in bands split
        // where that changes: any piece reaching in to where an end
        // stops short (one beside a hole's head or sill too).
        // (An end can run on past its corner, too: `cut` below 0.)
        let stops = |e: SkinEnd| e.cut.max(e.above).max(0.0) + 1e-4;
        let (at_start, at_end) = (from <= start + stops(ends.0), to >= end - stops(ends.1));
        let (from_corner, to_corner) = (from <= start + 1e-4, to >= end - 1e-4);
        let mut cuts = vec![low, high];
        for (here, e) in [(at_start, ends.0), (at_end, ends.1)] {
            for height in [e.height, e.high] {
                if here && height > low + 0.01 && height < high - 0.01 {
                    cuts.push(height);
                }
            }
        }
        cuts.sort_by(f32::total_cmp);
        for band in cuts.windows(2) {
            let (low, high) = (band[0], band[1]);
            let from = match (from_corner, at_start) {
                (true, _) => start + ends.0.at(low),
                (false, true) => from.max(start + ends.0.at(low)),
                _ => from,
            };
            let to = match (to_corner, at_end) {
                (true, _) => end - ends.1.at(low),
                (false, true) => to.min(end - ends.1.at(low)),
                _ => to,
            };
            if to - from < 0.01 || high - low < 0.01 {
                continue;
            }
            // Round a sharp outside corner the part in behind the face
            // stops short, where it would poke out through the next face;
            // into an angled inside corner the part out of it stops short,
            // meeting the next face's skin on the line halving the corner.
            let tan = |cos: f32| (cos.clamp(-1.0, 1.0).acos() / 2.0).tan();
            let mitred = |here: bool, e: SkinEnd, cos: f32| {
                if here && e.mitre && low < e.height - 1e-4 {
                    (far * tan(cos)).min(length)
                } else {
                    0.0
                }
            };
            let buried = (
                if from_corner { behind.0 } else { 0.0 },
                if to_corner { behind.1 } else { 0.0 },
            );
            let proud = (
                mitred(from_corner, ends.0, face.beside.0.dot(d)),
                mitred(to_corner, ends.1, face.beside.1.dot(d)),
            );
            let mut slab = |from: f32, to: f32, (near, far): (f32, f32)| {
                if to - from < 0.01 || far - near < 1e-4 {
                    return;
                }
                let middle = face.a + d * ((from + to) / 2.0) + normal * ((near + far) / 2.0);
                out.push(Block {
                    name,
                    center: Vec3::new(middle.x, (low + high) / 2.0, middle.y),
                    rotation: turn(d),
                    size: Vec3::new(to - from, high - low, far - near),
                    look: look.clone(),
                });
            };
            if buried == (0.0, 0.0) && proud == (0.0, 0.0) {
                slab(from, to, (near, far));
                continue;
            }
            slab(
                from.max(start + buried.0.max(proud.0)),
                to.min(end - buried.1.max(proud.1)),
                (near, far),
            );
            // Out of the face only, where the part behind stops short.
            slab(from, to.min(start + buried.0), (0.0, far));
            slab(from.max(end - buried.1), to, (0.0, far));
            // Between, a prism to the halving line: from the corner `at`
            // (along the face) going `way`, it reaches `short` along at
            // `depth` (in behind the face, or out of it).
            for (short, depth, at, way, edge) in [
                (buried.0, near, start, 1.0, from),
                (buried.1, near, end, -1.0, to),
                (proud.0, far, start, 1.0, from),
                (proud.1, far, end, -1.0, to),
            ] {
                let reach = (edge - at) * way;
                if short == 0.0 || reach >= short - 1e-4 {
                    continue;
                }
                let point = |s: f32, h: f32| face.a + d * (at + s * way) + normal * h;
                let quad = [
                    point(reach, 0.0),
                    point(short, 0.0),
                    point(short, depth),
                    point(reach, depth * reach / short),
                ];
                // (From the corner itself or a hair from it, one
                // triangle: the other has next to no area, and its
                // sliver's faces lay all but in the first's.)
                let triangles = if reach > SHORT { 2 } else { 1 };
                for corners in [[quad[0], quad[1], quad[2]], [quad[0], quad[2], quad[3]]]
                    .into_iter()
                    .take(triangles)
                {
                    out.extend(super::prism(name, corners, (low, high), look));
                }
            }
        }
    };
    let mut at = start;
    // Shaped tops: what a shaped hole leaves of its box, on the skin.
    let mut fills = Vec::new();
    for (k, &(from, to, sill, head, reach)) in face.holes.iter().enumerate() {
        let wider = if round_trim { reach } else { 0.0 };
        let (from, to) = (from - wider - SHORT, to + wider + SHORT);
        // A door's casing runs over its head too.
        let (sill, head) = (sill - SHORT, head + wider + SHORT);
        // The hole, and the bands its head and sill take: the skin is
        // left out of each, column by column between their sides.
        let mut cut = vec![(from, to, sill, head)];
        cut.extend(
            face.bands
                .get(k)
                .into_iter()
                .flatten()
                .map(|&(a, b, low, high)| (a - SHORT, b + SHORT, low - SHORT, high + SHORT)),
        );
        cut.retain(|c| c.2 < top && c.3 > bottom);
        if cut.is_empty() {
            continue;
        }
        let left = cut.iter().map(|c| c.0).fold(f32::MAX, f32::min).max(at);
        let right = cut.iter().map(|c| c.1).fold(f32::MIN, f32::max).max(left);
        piece(at, left, bottom, top);
        let mut sides: Vec<f32> = cut
            .iter()
            .flat_map(|c| [c.0, c.1])
            .map(|x| x.clamp(left, right))
            .collect();
        sides.sort_by(f32::total_cmp);
        sides.dedup_by(|a, b| (*a - *b).abs() < 1e-4);
        for column in sides.windows(2) {
            let (x0, x1) = (column[0], column[1]);
            let mut gaps: Vec<(f32, f32)> = cut
                .iter()
                .filter(|c| c.0 <= x0 + 1e-4 && c.1 >= x1 - 1e-4)
                .map(|c| (c.2, c.3))
                .collect();
            gaps.sort_by(|a, b| a.0.total_cmp(&b.0));
            let mut y = bottom;
            for (low, high) in gaps {
                piece(x0, x1, y, low.clamp(bottom, top));
                y = y.max(high.min(top));
            }
            piece(x0, x1, y, top);
        }
        at = right;
        if let Some(Some(shape)) = face.shapes.get(k)
            && sill < top
            && head > bottom
        {
            fills.extend(super::openings::shaped::skin_fill(
                face,
                shape,
                (from, to, sill.max(bottom), head.min(top)),
                wider + SHORT,
                (name, (near, far), look),
            ));
        }
    }
    piece(at, end, bottom, top);
    out.extend(fills);
    out
}

/// How far a corner board stands out of a finish's face, and how wide it
/// is along each face: 3.5 cm by 10 cm.
pub(super) const CORNER_BOARD: (f32, f32) = (0.1, 0.3);

/// Corner boards (in the plan's trim colour) up the outside corners at
/// `face`'s ends, from `bottom` to `top`, so the courses, battens or ribs
/// of the two faces meeting there end under them as on a real house. The
/// face whose corner is its start reaches over the corner to close it.
fn corner_boards(plan: &Plan, face: &Face, (bottom, top): (f32, f32)) -> Vec<Block> {
    let (out, wide) = CORNER_BOARD;
    let length = face.a.distance(face.b);
    let d = (face.b - face.a) / length;
    let normal = d.perp();
    let mut boards = Vec::new();
    for (corner, at_start) in [(face.reflex.0, true), (face.reflex.1, false)] {
        if !corner || top - bottom < 0.01 {
            continue;
        }
        let look = part(Material::Wood, plan.settings.trim_color, 0.0);
        // Round a corner at another angle than square, each board stops
        // at the corner, the two not overlapping (a notch between them
        // over the skins' corner: not mitred yet).
        let square = (if at_start {
            face.beside.0
        } else {
            face.beside.1
        })
        .dot(d)
        .abs()
            < 1e-4;
        let (from, to) = match (at_start, square) {
            (true, true) => (-(PROUD + out), wide - PROUD - out),
            (true, false) => (0.0, wide - PROUD - out),
            (false, true) => (length - wide, length + PROUD),
            (false, false) => (length - wide, length),
        };
        let middle = face.a + d * ((from + to) / 2.0) + normal * (PROUD + out / 2.0);
        boards.push(Block {
            name: "CornerBoard",
            center: Vec3::new(middle.x, (bottom + top) / 2.0, middle.y),
            rotation: turn(d),
            size: Vec3::new(to - from, top - bottom, out),
            look,
        });
    }
    boards
}

/// The layer on the outside of the wall at `index`: its finish
/// (`wall_sides`), else the plan's Cladding, if either. Gables take it
/// too.
pub(super) fn outside_layer(plan: &Plan, index: usize) -> Option<Layer> {
    wall_sides::outside_finish(plan, index)
        .map(|side| side.layer())
        .or_else(|| plan.settings.cladding.clone())
}

/// How far the outside of the wall at `index` stands out of the wall's
/// own outer face: its skin's 0.01 plus its finish's relief (bricks,
/// siding courses), or 0 with no outside layer. A trim laid over the
/// wall (a belly band) stands off by this to sit on the relief's faces.
/// Corner boards stand further out at the corners only
/// (`corner_boards`).
pub(super) fn outside_reach(plan: &Plan, index: usize) -> f32 {
    if outside_layer(plan, index).is_none() {
        return 0.0;
    }
    let relief = wall_sides::outside_finish(plan, index)
        .and_then(|side| side.finish.relief())
        .map_or(0.0, |relief| relief.out());
    PROUD + relief
}

/// How `layer` is drawn.
pub(super) fn outside_look(layer: &Layer) -> Look {
    part(layer.material, layer.color, 0.0).with_variant(layer.variant.as_deref())
}

/// The part of `face` from `from` to `to` along it, with the holes in that
/// stretch, and no corners of its own.
fn strip(face: &Face, from: f32, to: f32) -> Face {
    let d = (face.b - face.a).normalize_or_zero();
    let mut holes = Vec::new();
    let mut shapes = Vec::new();
    let mut bands = Vec::new();
    for (k, &(a, b, sill, head, reach)) in face.holes.iter().enumerate() {
        if b > from && a < to {
            holes.push((a - from, b - from, sill, head, reach));
            shapes.push(face.shapes.get(k).cloned().flatten());
            bands.push(
                face.bands
                    .get(k)
                    .into_iter()
                    .flatten()
                    .map(|&(a, b, low, high)| (a - from, b - from, low, high))
                    .collect(),
            );
        }
    }
    Face {
        a: face.a + d * from,
        b: face.a + d * to,
        holes,
        reflex: (false, false),
        wall: face.wall,
        top: face.top,
        reveals: Vec::new(),
        shapes,
        bands,
        beside: (d.perp(), d.perp()),
    }
}

/// `face` with a hole from the floor up over each of `decks` (from and to
/// along it), taking in the openings over them, in order along it.
fn with_decks(face: &Face, decks: &[(f32, f32)]) -> Face {
    let mut spans = decks.to_vec();
    let mut holes = Vec::new();
    for (k, &hole) in face.holes.iter().enumerate() {
        let (from, to, .., reach) = hole;
        match spans
            .iter_mut()
            .find(|(a, b)| to + reach > *a && from - reach < *b)
        {
            Some(span) => *span = (span.0.min(from - reach), span.1.max(to + reach)),
            None => holes.push((
                hole,
                (
                    face.shapes.get(k).cloned().flatten(),
                    face.bands.get(k).cloned().unwrap_or_default(),
                ),
            )),
        }
    }
    holes.extend(
        spans
            .into_iter()
            .map(|(from, to)| ((from, to, 0.0, f32::MAX, 0.0), (None, Vec::new()))),
    );
    holes.sort_by(|x, y| x.0.0.total_cmp(&y.0.0));
    let (holes, extra): (Vec<_>, Vec<_>) = holes.into_iter().unzip();
    let (shapes, bands) = extra.into_iter().unzip();
    Face {
        a: face.a,
        b: face.b,
        holes,
        reflex: face.reflex,
        wall: face.wall,
        top: face.top,
        reveals: Vec::new(),
        shapes,
        bands,
        beside: face.beside,
    }
}

/// The cladding and plinth on the outer faces of the wall at `index`.
pub(super) fn cladding_blocks(plan: &Plan, layout: &Layout, index: usize) -> Vec<Block> {
    let s = &plan.settings;
    let cladding = outside_layer(plan, index);
    if cladding.is_none() && s.plinth.is_none() {
        return Vec::new();
    }
    // A finish lines its texture up across its pieces, at its real size;
    // the plan's own Cladding stays as it always was.
    let finished = wall_sides::outside_finish(plan, index);
    let wall = &plan.walls[index];
    let base = -s.floor_thickness;
    let mut out = Vec::new();
    // How high each kind of skin reaches at a corner of a face, for
    // `skin_ends`.
    let top_at = |face: &Face, corner: Vec2| {
        face.wall.map(|i| {
            let wall = &plan.walls[i];
            (wall.top_at((corner - wall.start).dot(wall.direction())), i)
        })
    };
    let cladding_cover = |face: &Face, corner: Vec2| {
        top_at(face, corner)
            .filter(|&(_, i)| outside_layer(plan, i).is_some())
            .map(|(top, _)| top - TOP_LIP)
    };
    let plinth_cover = |face: &Face, corner: Vec2| {
        let (height, _) = s.plinth.as_ref()?;
        top_at(face, corner).map(|(top, _)| height.min(top - base))
    };
    for outer in outer_faces(plan, layout) {
        let all = faces(plan, &outer, true);
        for (k, face) in all
            .iter()
            .enumerate()
            .filter(|(_, f)| f.wall == Some(index))
        {
            let along = |p: Vec2| (p - wall.start).dot(wall.direction());
            // Under the wall's top all along the face.
            let top = wall.top_at(along(face.a)).min(wall.top_at(along(face.b)));
            let plinth = s
                .plinth
                .as_ref()
                .map(|(height, layer)| (height.min(top - base), layer));
            // A level above with no plinth: from `TOP_LIP` lower, where the
            // level below's skin stops under its walls' top, so no seam
            // (its skin's lit top) shows along the floor line between.
            let foot = if plan.on_walls_below {
                base - TOP_LIP
            } else {
                base
            };
            let above = plinth.map_or(foot, |(height, _)| height.max(base));
            // Porches: behind a raised porch's deck the plinth stops at
            // the floor and the cladding comes down to it.
            let decks = match plinth {
                Some((height, _)) if height > 0.01 => {
                    porches::decks_along(plan, layout, face.a, face.b)
                }
                _ => Vec::new(),
            };
            let strips: Vec<Face> = decks
                .iter()
                .map(|&(from, to)| strip(face, from, to))
                .collect();
            // Just under the wall's own top, so the two tops don't lie in
            // one plane and flicker.
            let skin_top = top - TOP_LIP;
            if let Some(layer) = &cladding {
                let depth = layer.thickness.min(wall.thickness / 2.0);
                let ends = skin_ends(plan, layout, &all, k, PROUD, &cladding_cover);
                // Siding's courses, boards and battens stand prouder than
                // a door casing's foot: they stop at the casing's sides
                // and head, which stands out past them
                // (`openings::casing_proud`), as siding butts into a
                // casing, not over it. (Brick and stone go round a door
                // with their own heads.)
                let relief_round_trim = finished
                    .and_then(|side| side.finish.relief())
                    .is_some_and(|relief| relief.butts_casings());
                let mut pieces = skin(
                    face,
                    "Cladding",
                    (above, skin_top),
                    (-depth, PROUD),
                    relief_round_trim,
                    ends,
                    &outside_look(layer),
                );
                for strip in &strips {
                    pieces.extend(skin(
                        strip,
                        "Cladding",
                        (0.0_f32.max(base), above),
                        (-depth, PROUD),
                        false,
                        (SkinEnd::CORNER, SkinEnd::CORNER),
                        &outside_look(layer),
                    ));
                }
                let d = (face.b - face.a).normalize_or_zero();
                let pieces: Vec<Block> = pieces
                    .into_iter()
                    .map(|block| {
                        if finished.is_some() {
                            lined_up_on_face(block, d)
                        } else {
                            block
                        }
                    })
                    .collect();
                // The finish's courses, battens or ribs over its skin.
                let relief = finished.and_then(|side| side.finish.relief());
                out.extend(
                    relief
                        .map(|r| wall_sides::relief_block(r, &pieces, &outside_look(layer)))
                        .into_iter()
                        .flatten(),
                );
                out.extend(pieces);
                // Up to a sloping top (a wall with a Rise), too.
                if finished.is_some() {
                    let tops = (
                        wall.top_at(along(face.a)) - TOP_LIP,
                        wall.top_at(along(face.b)) - TOP_LIP,
                    );
                    out.extend(wall_sides::sloped_top(
                        "Cladding",
                        face,
                        skin_top,
                        tops,
                        (-depth, PROUD),
                        ends,
                        &outside_look(layer),
                    ));
                }
                for corner in [face.a, face.b] {
                    out.extend(
                        foot_strip(
                            plan,
                            layout,
                            index,
                            corner,
                            ("Cladding", &|top| top - TOP_LIP),
                            &outside_look(layer),
                        )
                        .into_iter()
                        .map(|(block, along)| {
                            if finished.is_some() {
                                lined_up_on_face(block, along)
                            } else {
                                block
                            }
                        }),
                    );
                }
                if relief.is_some_and(|r| r.wants_corner_boards()) {
                    // Under the skins' tops: its top would lie in the
                    // plane of the wall's, or of a skin it reaches over.
                    // On a level above, from as far down as the level
                    // below's boards stop under theirs.
                    let bottom = if plan.on_walls_below && plinth.is_none() {
                        above - SHORT
                    } else {
                        above
                    };
                    out.extend(corner_boards(plan, face, (bottom, skin_top - SHORT)));
                }
            }
            if let Some((height, layer)) = plinth {
                let depth = layer.thickness.min(wall.thickness / 2.0);
                // Porches: a hole over each deck, from the floor up.
                let face = &with_decks(face, &decks);
                out.extend(skin(
                    face,
                    "Plinth",
                    (base, height),
                    (-depth, PLINTH_PROUD),
                    // It stands out past a door casing's foot: the casing
                    // runs down to the threshold and the plinth stops at
                    // its side.
                    true,
                    skin_ends(plan, layout, &all, k, PLINTH_PROUD, &plinth_cover),
                    &outside_look(layer),
                ));
            }
        }
    }
    if let Some(layer) = &cladding {
        out.extend(end_caps(plan, layout, index, layer, finished.is_some()));
    }
    out
}

/// The end caps of the wall at `index` on the building's outline (its
/// outside [`OpenEnd`]s) in its outside `layer`: a skin `PROUD` thick
/// over its end face, reaching round the corners of the skins on its
/// faces, so the brick or siding turns the corner. `finished`: the layer
/// is a finish, lined up across its pieces, with its relief.
fn end_caps(
    plan: &Plan,
    layout: &Layout,
    index: usize,
    layer: &Layer,
    finished: bool,
) -> Vec<Block> {
    let look = outside_look(layer);
    let relief = wall_sides::outside_finish(plan, index).and_then(|side| side.finish.relief());
    open_ends(plan, layout, index)
        .into_iter()
        .filter(|end| end.outside)
        .flat_map(|end| {
            let pieces: Vec<Block> =
                end_cap(plan, index, &end, end.across, ("Cladding", end.top), &look)
                    .into_iter()
                    .map(|(block, along)| {
                        if finished {
                            lined_up_on_face(block, along)
                        } else {
                            block
                        }
                    })
                    .collect();
            relief
                .map(|r| wall_sides::relief_block(r, &pieces, &look))
                .into_iter()
                .flatten()
                .chain(pieces)
                .collect::<Vec<_>>()
        })
        .collect()
}

/// Where the wall at `index` is a T-junction's stem at an angle on the
/// joint of two walls as thick as each other but not as high, its foot
/// stands as high as the taller one (`floor_plan::mitre_top`), so over the
/// lower one its face along theirs shows: a skin `PROUD` thick on it,
/// from the joint or the stem's nearer corner on the lower one to its
/// farther one, from the lower one's top up to `top` of the stem's foot's
/// top, in `look`; with the way its face runs. Made for `corner` that
/// farther corner (where the stem's face's skin ends), so only once.
pub(super) fn foot_strip(
    plan: &Plan,
    layout: &Layout,
    index: usize,
    corner: Vec2,
    (name, top): (&'static str, &dyn Fn(f32) -> f32),
    look: &Look,
) -> Vec<(Block, Vec2)> {
    let stem = &plan.walls[index];
    let top_of = |wall: &Wall, at: Vec2| wall.top_at((at - wall.start).dot(wall.direction()));
    for (node, &at) in layout.nodes.iter().enumerate() {
        let there: Vec<&Segment> = layout
            .segments
            .iter()
            .filter(|s| s.nodes.contains(&node))
            .collect();
        let away = |s: &Segment| {
            plan.walls[s.wall].direction() * if s.nodes[0] == node { 1.0 } else { -1.0 }
        };
        let through: Vec<&&Segment> = there.iter().filter(|s| s.wall != index).collect();
        let (Some(foot), [x, y]) = (there.iter().find(|s| s.wall == index), through.as_slice())
        else {
            continue;
        };
        if there.len() != 3 || away(x).dot(away(y)) > -0.999 {
            continue;
        }
        let (a, b) = (&plan.walls[x.wall], &plan.walls[y.wall]);
        let u = away(x);
        let half = a.thickness / 2.0;
        if (a.thickness - b.thickness).abs() > 1e-3
            || away(foot).dot(u).abs() < 0.01
            || corner.distance(at) > 4.0 * a.thickness.max(stem.thickness)
        {
            continue;
        }
        // The stem's corners on their face, along `u` from the joint.
        let d = stem.direction();
        let n = d.perp() * stem.thickness / 2.0;
        let (p, q) = if foot.nodes[0] == node {
            (foot.start_a, foot.start_b)
        } else {
            (foot.end_a, foot.end_b)
        };
        let corners = [stem.start + d * p + n, stem.start + d * q - n];
        let side = u.perp() * u.perp().dot(corners[0] - at).signum();
        let s = corners.map(|c| (c - at).dot(u));
        // The lower one's side of the joint (`u` or back).
        let (low, high) = (top_of(a, at), top_of(b, at));
        let way = if low < high { 1.0 } else { -1.0 };
        let (low, high) = (low.min(high), low.max(high));
        let far = if s[0] * way > s[1] * way { 0 } else { 1 };
        let near = (s[1 - far] * way).max(0.0) * way;
        if corners[far].distance(corner) > 2e-3 || s[far] * way < 1e-3 {
            continue;
        }
        let top = top(high.min(top_of(stem, at)));
        if high < low + 0.01 || top < low + 0.01 {
            return Vec::new();
        }
        let (start, end) = (at + u * near + side * half, at + u * s[far] + side * half);
        // With the open side (over the lower wall, away from the stem) on
        // its left.
        let (from, to) = if (end - start).perp().dot(side) < 0.0 {
            (start, end)
        } else {
            (end, start)
        };
        let face = Face {
            a: from,
            b: to,
            holes: Vec::new(),
            reflex: (false, false),
            wall: Some(index),
            top: f32::INFINITY,
            reveals: Vec::new(),
            shapes: Vec::new(),
            beside: (-side, -side),
            bands: Vec::new(),
        };
        let along = (to - from).normalize_or_zero();
        return skin(
            &face,
            name,
            (low, top),
            (0.0, PROUD),
            false,
            (SkinEnd::CORNER, SkinEnd::CORNER),
            look,
        )
        .into_iter()
        .map(|block| (block, along))
        .collect();
    }
    Vec::new()
}

/// A cap over the end face of the wall at `index` at `end`, `across` it
/// (along its direction's `perp`), from `end.low` up to `top`, `PROUD`
/// thick, in `look`; each piece with the way its face runs.
pub(super) fn end_cap(
    plan: &Plan,
    index: usize,
    end: &OpenEnd,
    (u0, u1): (f32, f32),
    (name, top): (&'static str, f32),
    look: &Look,
) -> Vec<(Block, Vec2)> {
    let wall = &plan.walls[index];
    let d = wall.direction();
    let point = |across: f32| wall.start + d * end.at + d.perp() * across;
    // With the open side (out of the end) on its left.
    let (a, b) = if end.out > 0.0 {
        (point(u1), point(u0))
    } else {
        (point(u0), point(u1))
    };
    let face = Face {
        a,
        b,
        holes: Vec::new(),
        reflex: (false, false),
        wall: Some(index),
        top: f32::INFINITY,
        reveals: Vec::new(),
        shapes: Vec::new(),
        bands: Vec::new(),
        beside: (d.perp(), d.perp()),
    };
    let along = (b - a).normalize_or_zero();
    skin(
        &face,
        name,
        (end.low, top),
        (0.0, PROUD),
        false,
        (SkinEnd::CORNER, SkinEnd::CORNER),
        look,
    )
    .into_iter()
    .map(|block| (block, along))
    .collect()
}
