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
            // Anticlockwise, the inside is each edge's left: out is its
            // right.
            let normal = |i: usize| {
                (outline[(i + 1) % n] - outline[i])
                    .normalize_or_zero()
                    .perp()
            };
            let mut out: Vec<Vec2> = (0..n)
                .map(|k| {
                    let before = (k + n - 1) % n;
                    outline[k]
                        - roofs::velocity((normal(before), half(before)), (normal(k), half(k)))
                })
                .collect();
            out.reverse();
            out
        })
        .collect()
}

/// A skin over `face` (the outside on its left), from `near` (negative:
/// in behind the face) to `far` out of it, from `bottom` to `top` up,
/// cut round the holes in it that reach into that height; `round_trim`
/// cuts it round a door's casing too (the casing's reach past the hole's
/// sides), for a skin standing prouder than the casing's foot.
pub(super) fn skin(
    face: &Face,
    name: &'static str,
    (bottom, top): (f32, f32),
    (near, far): (f32, f32),
    round_trim: bool,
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
    if face.reflex.0 && far > 0.0 && top - bottom >= 0.01 {
        let middle = face.a + d * (-far / 2.0) + normal * (far / 2.0);
        out.push(Block {
            name,
            center: Vec3::new(middle.x, (bottom + top) / 2.0, middle.y),
            rotation: turn(d),
            size: Vec3::new(far, top - bottom, far),
            look: look.clone(),
        });
    }
    let mut piece = |from: f32, to: f32, low: f32, high: f32| {
        if to - from < 0.01 || high - low < 0.01 {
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

/// The part of `face` from `from` to `to` along it, with the holes in that
/// stretch, and no corners of its own.
fn strip(face: &Face, from: f32, to: f32) -> Face {
    let d = (face.b - face.a).normalize_or_zero();
    let mut holes = Vec::new();
    let mut shapes = Vec::new();
    for (k, &(a, b, sill, head, reach)) in face.holes.iter().enumerate() {
        if b > from && a < to {
            holes.push((a - from, b - from, sill, head, reach));
            shapes.push(face.shapes.get(k).cloned().flatten());
        }
    }
    Face {
        a: face.a + d * from,
        b: face.a + d * to,
        holes,
        reflex: (false, false),
        wall: face.wall,
        shapes,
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
            None => holes.push((hole, face.shapes.get(k).cloned().flatten())),
        }
    }
    holes.extend(
        spans
            .into_iter()
            .map(|(from, to)| ((from, to, 0.0, f32::MAX, 0.0), None)),
    );
    holes.sort_by(|x, y| x.0.0.total_cmp(&y.0.0));
    let (holes, shapes) = holes.into_iter().unzip();
    Face {
        a: face.a,
        b: face.b,
        holes,
        reflex: face.reflex,
        wall: face.wall,
        shapes,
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
    for outer in outer_faces(plan, layout) {
        for face in faces(plan, &outer).iter().filter(|f| f.wall == Some(index)) {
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
                let mut pieces = skin(
                    face,
                    "Cladding",
                    (above, skin_top),
                    (-depth, PROUD),
                    false,
                    &outside_look(layer),
                );
                for strip in &strips {
                    pieces.extend(skin(
                        strip,
                        "Cladding",
                        (0.0_f32.max(base), above),
                        (-depth, PROUD),
                        false,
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
                        &outside_look(layer),
                    ));
                }
                if relief.is_some_and(|r| r.wants_corner_boards()) {
                    out.extend(corner_boards(plan, face, (above, top)));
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
                    &outside_look(layer),
                ));
            }
        }
    }
    out
}
