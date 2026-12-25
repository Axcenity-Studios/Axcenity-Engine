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
                vec![outline[k] - a.0 * a.1, outline[k] - b.0 * b.1]
            } else {
                vec![outline[k] - roofs::velocity(a, b)]
            }
        })
        .collect()
}

/// How a skin ends at one of its face's corners (`skin_ends`): `cut`
/// short of the corner up to `height`, and `above` short of it over that.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct SkinEnd {
    pub cut: f32,
    pub height: f32,
    pub above: f32,
}

impl SkinEnd {
    /// Right to the corner, all the way up.
    pub(super) const CORNER: SkinEnd = SkinEnd {
        cut: 0.0,
        height: f32::INFINITY,
        above: 0.0,
    };

    /// How far short of the corner it stops at `y` up.
    pub(super) fn at(self, y: f32) -> f32 {
        if y >= self.height - 1e-4 {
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
                [(a, top_a, other_t), (b, top_b, b_t)]
                    if a.dot(b) < -0.999
                        && a.dot(d).abs() < 0.01
                        && (other_t - b_t).abs() < 1e-3 =>
                {
                    (full, top_a.min(top_b), other_t)
                }
                // Running on through a T-junction, beside the stem: over the
                // wall running on from it, as thick.
                [(a, top_a, a_t), (b, top_b, b_t)]
                    if (a.dot(ahead) > 0.99 && (a_t - t).abs() < 1e-3)
                        || (b.dot(ahead) > 0.99 && (b_t - t).abs() < 1e-3) =>
                {
                    let top = if a.dot(ahead) > 0.99 { top_a } else { top_b };
                    (full, top, 0.0)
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
    let flush = |face: &Face, corner: Vec2| {
        face.wall.is_some_and(|index| {
            let wall = &plan.walls[index];
            let along = (corner - wall.start).dot(wall.direction());
            square_ends(plan, layout, index)
                .into_iter()
                .any(|end| (end - along).abs() < 2e-3)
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
        open.iter()
            .find(|end| (end.at - along).abs() <= end.reach + 2e-3)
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
                },
                _ => SkinEnd::CORNER,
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
            if let Some((height, run)) = next
                .filter(|_| !flush_here)
                .and_then(|next| run_on(plan, layout, face, next, corner))
            {
                return SkinEnd {
                    cut,
                    height,
                    above: -run,
                };
            }
            // Over the lower wall it stops against, an end cap closes it.
            match cap {
                Some((cap, _)) => SkinEnd {
                    cut,
                    height: cap.low,
                    above: 0.0,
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
                },
                None => SkinEnd {
                    cut,
                    height: f32::INFINITY,
                    above: cut,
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
                },
                None => SkinEnd {
                    cut: 0.0,
                    height: below.unwrap_or(f32::NEG_INFINITY),
                    above: SHORT,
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
                },
                _ => SkinEnd {
                    cut,
                    height: f32::INFINITY,
                    above: cut,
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

/// Where the wall behind `next` ends square at `corner` against the side
/// of the wall behind `face`, lower than it: how high that end reaches,
/// and how far past the corner `face`'s skin runs on over it: to the
/// middle of the lower wall (a T-junction's stem, the next room's skin
/// running on from the other side), or to the end of `face`'s wall where
/// it ends over the lower wall (running on through a corner, its end
/// cap there).
fn run_on(
    plan: &Plan,
    layout: &Layout,
    face: &Face,
    next: &Face,
    corner: Vec2,
) -> Option<(f32, f32)> {
    let (index, other) = (face.wall?, next.wall?);
    let (wall, lower) = (&plan.walls[index], &plan.walls[other]);
    // Not up a sloping top, which `sloped_top` lays face by face.
    if wall.rise.abs() > 1e-4 {
        return None;
    }
    let (d, dn) = (wall.direction(), lower.direction());
    if d.dot(dn).abs() > 0.01 {
        return None;
    }
    let lower_at = (corner - lower.start).dot(dn);
    let end = square_ends(plan, layout, other)
        .into_iter()
        .find(|end| (end - lower_at).abs() < 2e-3)?;
    let height = lower.top_at(end);
    let along = (corner - wall.start).dot(d);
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
    Some((height, (to - along).abs()))
}

/// A skin over `face` (the outside on its left), from `near` (negative:
/// in behind the face) to `far` out of it, from `bottom` to `top` up,
/// cut round the holes in it that reach into that height; `round_trim`
/// cuts it round a door's casing too (the casing's reach past the hole's
/// sides), for a skin standing prouder than the casing's foot. `ends`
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
        let middle = face.a + d * (-far / 2.0) + normal * (far / 2.0);
        out.push(Block {
            name,
            center: Vec3::new(middle.x, (bottom + post_top) / 2.0, middle.y),
            rotation: turn(d),
            size: Vec3::new(far, post_top - bottom, far),
            look: look.clone(),
        });
    }
    let mut piece = |from: f32, to: f32, low: f32, high: f32| {
        // A piece at a corner ends there as `ends` says, in bands split
        // where that changes: any piece reaching in to where an end
        // stops short (one beside a hole's head or sill too).
        // (An end can run on past its corner, too: `cut` below 0.)
        let short = |e: SkinEnd| e.cut.max(e.above).max(0.0) + 1e-4;
        let (at_start, at_end) = (from <= start + short(ends.0), to >= end - short(ends.1));
        let (from_corner, to_corner) = (from <= start + 1e-4, to >= end - 1e-4);
        let mut cuts = vec![low, high];
        for (here, e) in [(at_start, ends.0), (at_end, ends.1)] {
            if here && e.height > low + 0.01 && e.height < high - 0.01 {
                cuts.push(e.height);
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
            let middle = face.a + d * ((from + to) / 2.0) + normal * ((near + far) / 2.0);
            out.push(Block {
                name,
                center: Vec3::new(middle.x, (low + high) / 2.0, middle.y),
                rotation: turn(d),
                size: Vec3::new(to - from, high - low, far - near),
                look: look.clone(),
            });
        }
    };
    let mut at = start;
    // Shaped tops: what a shaped hole leaves of its box, on the skin.
    let mut fills = Vec::new();
    for (k, &(from, to, sill, head, reach)) in face.holes.iter().enumerate() {
        let wider = if round_trim { reach } else { 0.0 };
        let (from, to) = (from - wider - SHORT, to + wider + SHORT);
        let (sill, head) = (sill - SHORT, head + SHORT);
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
const CORNER_BOARD: (f32, f32) = (0.1, 0.3);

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
        let (from, to) = if at_start {
            (-(PROUD + out), wide - PROUD - out)
        } else {
            (length - wide, length + PROUD)
        };
        let middle = face.a + d * ((from + to) / 2.0) + normal * (PROUD + out / 2.0);
        boards.push(Block {
            name: "CornerBoard",
            center: Vec3::new(middle.x, (bottom + top) / 2.0, middle.y),
            rotation: turn(d),
            size: Vec3::new(to - from, top - bottom, out),
            look: part(Material::Wood, plan.settings.trim_color, 0.0),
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
        shapes,
        bands,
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
        shapes,
        bands,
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
            let above = plinth.map_or(base, |(height, _)| height.max(base));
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
                let mut pieces = skin(
                    face,
                    "Cladding",
                    (above, skin_top),
                    (-depth, PROUD),
                    false,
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
                    relief.and_then(|r| wall_sides::relief_block(r, &pieces, &outside_look(layer))),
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
                if relief.is_some_and(|r| r.wants_corner_boards()) {
                    // Under the skins' tops: its top would lie in the
                    // plane of the wall's, or of a skin it reaches over.
                    out.extend(corner_boards(plan, face, (above, skin_top - SHORT)));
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
                .and_then(|r| wall_sides::relief_block(r, &pieces, &look))
                .into_iter()
                .chain(pieces)
                .collect::<Vec<_>>()
        })
        .collect()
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
        shapes: Vec::new(),
        bands: Vec::new(),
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
