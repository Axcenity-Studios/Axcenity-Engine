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
const PROUD: f32 = 0.01;
/// Units a plinth stands proud of the wall's face, out past the cladding.
const PLINTH_PROUD: f32 = 0.06;
/// Units a layer stops short of a hole's sides, sill and head, so the
/// hole's sides are the wall's own and nothing shimmers there.
const SHORT: f32 = 0.005;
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
            if a.0.perp_dot(b.0).abs() < 1e-6 && a.0.dot(b.0) > 0.0 && (a.1 - b.1).abs() > 1e-3 {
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
    let end = |corner: Vec2, reflex: bool, next: Option<&Face>, last: bool| {
        let flush_here = flush(face, corner);
        if !reflex {
            let next_flush = next.is_some_and(|next| flush(next, corner));
            let next_skin = next.is_some_and(|next| cover(next, corner).is_some());
            let cut = if flush_here || (last && !next_flush && next_skin) {
                far
            } else {
                0.0
            };
            SkinEnd {
                cut,
                height: f32::INFINITY,
                above: cut,
            }
        } else if flush_here {
            SkinEnd {
                cut: 0.0,
                height: next
                    .and_then(|next| cover(next, corner))
                    .unwrap_or(f32::NEG_INFINITY),
                above: SHORT,
            }
        } else {
            SkinEnd::CORNER
        }
    };
    let before = faces.iter().find(|f| f.b.distance(face.a) < 1e-3);
    let after = faces.iter().find(|f| f.a.distance(face.b) < 1e-3);
    (
        end(face.a, face.reflex.0, before, false),
        end(face.b, face.reflex.1, after, true),
    )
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
        // where that changes.
        let (at_start, at_end) = (from <= start + 1e-4, to >= end - 1e-4);
        let mut cuts = vec![low, high];
        for (here, e) in [(at_start, ends.0), (at_end, ends.1)] {
            if here && e.height > low + 0.01 && e.height < high - 0.01 {
                cuts.push(e.height);
            }
        }
        cuts.sort_by(f32::total_cmp);
        for band in cuts.windows(2) {
            let (low, high) = (band[0], band[1]);
            let from = if at_start {
                start + ends.0.at(low)
            } else {
                from
            };
            let to = if at_end { end - ends.1.at(low) } else { to };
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
        if !(sill < top && head > bottom) {
            continue;
        }
        piece(at, from, bottom, top);
        piece(from, to, bottom, sill.max(bottom));
        piece(from, to, head.min(top), top);
        at = to;
        if let Some(Some(shape)) = face.shapes.get(k) {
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
        let all = faces(plan, &outer);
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
            // Just under the wall's own top, so the two tops don't lie in
            // one plane and flicker.
            let skin_top = top - TOP_LIP;
            if let Some(layer) = &cladding {
                let depth = layer.thickness.min(wall.thickness / 2.0);
                let ends = skin_ends(plan, layout, &all, k, PROUD, &cladding_cover);
                let pieces = skin(
                    face,
                    "Cladding",
                    (above, skin_top),
                    (-depth, PROUD),
                    false,
                    ends,
                    &outside_look(layer),
                );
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
                    out.extend(corner_boards(plan, face, (above, top)));
                }
            }
            if let Some((height, layer)) = plinth {
                let depth = layer.thickness.min(wall.thickness / 2.0);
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
    out
}
