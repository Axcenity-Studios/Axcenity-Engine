//! Masonry and concrete that stand out of the wall as real shapes: each
//! brick, stone or form panel its own little block on the skin, the skin's
//! face left as the mortar or joint between them.
//!
//! The bricks and stones are traced from the photo's own displacement map
//! by `assets/finishes/bake.py` (`units`, into `<name>_units.json`), so
//! each block stands where the texture draws its brick or stone. Each is a
//! convex outline in units across and up one copy of the map (8 by 8, its
//! bottom left at the origin of the skin's texture: across from where the
//! face's line crosses the plan's origin, up from the plan's ground).
//! Whole ones are bevelled; one cut by a piece's edge (a door, a window, a
//! corner, the wall's top) is cut straight there, as a mason cuts one.

use std::collections::BTreeMap;
use std::sync::OnceLock;

use axcenity_mesh_edit::profile::Body;
use glam::{Vec2, Vec3};

use super::{Piece, cut, solid};
use crate::building::TILE_SIZE;

/// Whose units: which traced set.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Units {
    /// Brick's bricks (215 x 65 mm faces cut from ambientCG Bricks101).
    Brick,
    /// Fieldstone's stones (ambientCG Bricks102).
    Fieldstone,
    /// Board-formed concrete's form panels: four 1.4 m (4 unit) squares
    /// to a copy, the joints `bake.py` `concrete_marks` presses in between.
    Concrete,
    /// Cut stone's blocks (ambientCG Bricks038).
    Ashlar,
    /// Ledgestone's split stones, as `bake.py` `ledgestone` draws them.
    Ledgestone,
    /// Concrete block's blocks, as `bake.py` `concrete_block` draws them.
    ConcreteBlock,
    /// Painted brick's bricks, as `bake.py` `painted_brick` draws them.
    PaintedBrick,
    /// Half-timber's posts, rails and braces, as `bake.py` `half_timber`
    /// draws them.
    HalfTimber,
    /// Fish-scale shingles' exposed round butts, as `bake.py`
    /// `fish_scale_shingles` draws them.
    FishScale,
}

impl Units {
    /// Its outlines over one copy of the map, anticlockwise.
    pub fn shapes(self) -> &'static [Vec<Vec2>] {
        static BRICK: OnceLock<Vec<Vec<Vec2>>> = OnceLock::new();
        static FIELDSTONE: OnceLock<Vec<Vec<Vec2>>> = OnceLock::new();
        static CONCRETE: OnceLock<Vec<Vec<Vec2>>> = OnceLock::new();
        static ASHLAR: OnceLock<Vec<Vec<Vec2>>> = OnceLock::new();
        static LEDGESTONE: OnceLock<Vec<Vec<Vec2>>> = OnceLock::new();
        static CONCRETE_BLOCK: OnceLock<Vec<Vec<Vec2>>> = OnceLock::new();
        static PAINTED_BRICK: OnceLock<Vec<Vec<Vec2>>> = OnceLock::new();
        static HALF_TIMBER: OnceLock<Vec<Vec<Vec2>>> = OnceLock::new();
        static FISH_SCALE: OnceLock<Vec<Vec<Vec2>>> = OnceLock::new();
        match self {
            Units::HalfTimber => HALF_TIMBER.get_or_init(|| {
                traced(include_str!(
                    "../../../../../../assets/finishes/half_timber_units.json"
                ))
            }),
            Units::FishScale => FISH_SCALE.get_or_init(|| {
                traced(include_str!(
                    "../../../../../../assets/finishes/fish_scale_shingles_units.json"
                ))
            }),
            Units::Ashlar => ASHLAR.get_or_init(|| {
                traced(include_str!(
                    "../../../../../../assets/finishes/ashlar_units.json"
                ))
            }),
            Units::Ledgestone => LEDGESTONE.get_or_init(|| {
                traced(include_str!(
                    "../../../../../../assets/finishes/ledgestone_units.json"
                ))
            }),
            Units::ConcreteBlock => CONCRETE_BLOCK.get_or_init(|| {
                traced(include_str!(
                    "../../../../../../assets/finishes/concrete_block_units.json"
                ))
            }),
            Units::PaintedBrick => PAINTED_BRICK.get_or_init(|| {
                traced(include_str!(
                    "../../../../../../assets/finishes/painted_brick_units.json"
                ))
            }),
            Units::Brick => BRICK.get_or_init(|| {
                traced(include_str!(
                    "../../../../../../assets/finishes/brick_units.json"
                ))
            }),
            Units::Fieldstone => FIELDSTONE.get_or_init(|| {
                traced(include_str!(
                    "../../../../../../assets/finishes/fieldstone_units.json"
                ))
            }),
            Units::Concrete => CONCRETE.get_or_init(|| {
                // Each panel 0.02 in from its joint's middle.
                let (inset, side) = (0.02, TILE_SIZE / 2.0);
                let mut panels = Vec::new();
                for i in 0..2 {
                    for j in 0..2 {
                        let (x0, y0) = (i as f32 * side + inset, j as f32 * side + inset);
                        let (x1, y1) = (x0 + side - 2.0 * inset, y0 + side - 2.0 * inset);
                        panels.push(vec![
                            Vec2::new(x0, y0),
                            Vec2::new(x1, y0),
                            Vec2::new(x1, y1),
                            Vec2::new(x0, y1),
                        ]);
                    }
                }
                panels
            }),
        }
    }
}

/// The outlines in a `bake.py` units file.
fn traced(json: &str) -> Vec<Vec<Vec2>> {
    let file: serde_json::Value = serde_json::from_str(json).expect("a units file");
    file["units"]
        .as_array()
        .expect("units")
        .iter()
        .filter_map(|unit| {
            let corners: Vec<Vec2> = unit
                .as_array()?
                .iter()
                .filter_map(|p| {
                    let p = p.as_array()?;
                    Some(Vec2::new(
                        p.first()?.as_f64()? as f32,
                        p.get(1)?.as_f64()? as f32,
                    ))
                })
                .collect();
            (corners.len() >= 3 && area(&corners) > 0.0).then_some(corners)
        })
        .collect()
}

/// Twice the signed area of `polygon` (positive anticlockwise).
fn area(polygon: &[Vec2]) -> f32 {
    (0..polygon.len())
        .map(|i| polygon[i].perp_dot(polygon[(i + 1) % polygon.len()]))
        .sum()
}

/// Adds `set`'s units over `piece` to `bodies`: every copy of the map's
/// units that falls on it, `out` from its face. Each goes in the body of
/// the `square` (units across and up) its middle is in, keyed by the
/// square's place counted in squares across and up; with no `square`, all
/// in the body at (0, 0). One pass whatever the squares: laying the whole
/// map once for each square, keeping its own, took most of the time a
/// street of brick houses took to build (2026-12-26).
pub(super) fn lay(
    bodies: &mut BTreeMap<(i32, i32), Body>,
    square: Option<f32>,
    piece: &Piece,
    set: Units,
    (out, bevel): (f32, f32),
) {
    let shapes = set.shapes();
    let tiles =
        |a: f32, b: f32| (a / TILE_SIZE).floor() as i32 - 1..=(b / TILE_SIZE).floor() as i32 + 1;
    for ty in tiles(piece.low, piece.high) {
        for tx in tiles(piece.from, piece.to) {
            let offset = Vec2::new(tx as f32, ty as f32) * TILE_SIZE;
            for shape in shapes {
                let (lo, hi) = shape.iter().fold(
                    (Vec2::splat(f32::MAX), Vec2::splat(f32::MIN)),
                    |(lo, hi), &p| (lo.min(p + offset), hi.max(p + offset)),
                );
                if hi.x <= piece.from || lo.x >= piece.to || hi.y <= piece.low || lo.y >= piece.high
                {
                    continue;
                }
                let shape: Vec<Vec2> = shape.iter().map(|&p| p + offset).collect();
                let middle = (lo + hi) / 2.0;
                let key = square.map_or((0, 0), |side| {
                    let at = (middle / side).floor();
                    (at.x as i32, at.y as i32)
                });
                let body = bodies.entry(key).or_default();
                let whole = lo.x >= piece.from
                    && hi.x <= piece.to
                    && lo.y >= piece.low
                    && hi.y <= piece.high;
                if whole {
                    match inset(&shape, bevel) {
                        Some(front) => frustum(body, piece, &shape, &front, out),
                        None => frustum(body, piece, &shape, &shape, out),
                    }
                } else {
                    let points = cut(shape, |p| p.x - piece.from);
                    let points = cut(points, |p| piece.to - p.x);
                    let points = cut(points, |p| p.y - piece.low);
                    let points = cut(points, |p| piece.high - p.y);
                    if points.len() >= 3 && area(&points) > 1e-4 {
                        frustum(body, piece, &points, &points, out);
                    }
                }
            }
        }
    }
}

/// The convex `polygon` with each side moved `by` in, one corner for each
/// of its own: `None` where that leaves too little of it (a sliver, or
/// turned inside out). A side too short to stay (shorter than the bevel
/// at its corners eats) closes up to a point, its two corners there both,
/// so the front never folds over itself: folded, part of a stone's front
/// faced into the wall and drew black (2026-12-25).
fn inset(polygon: &[Vec2], by: f32) -> Option<Vec<Vec2>> {
    let n = polygon.len();
    // Each side's line moved in, and its way.
    let line = |i: usize| {
        let (a, b) = (polygon[i], polygon[(i + 1) % n]);
        let d = (b - a).normalize_or_zero();
        (a + d.perp() * by, d)
    };
    let meet = |i: usize, j: usize| {
        let ((p, d), (q, e)) = (line(i), line(j));
        let cross = d.perp_dot(e);
        if cross.abs() < 1e-6 {
            q
        } else {
            p + d * ((q - p).perp_dot(e) / cross)
        }
    };
    // The sides that stay: drop, one at a time, any whose moved line now
    // runs backwards between its neighbours' (it's been eaten).
    let mut kept: Vec<usize> = (0..n).collect();
    loop {
        if kept.len() < 3 {
            return None;
        }
        let m = kept.len();
        let eaten = (0..m).find(|&k| {
            let (before, side, after) = (kept[(k + m - 1) % m], kept[k], kept[(k + 1) % m]);
            let (from, to) = (meet(before, side), meet(side, after));
            (to - from).dot(line(side).1) < 1e-6
        });
        match eaten {
            Some(k) => {
                kept.remove(k);
            }
            None => break,
        }
    }
    // Each corner starts its side: where the last kept side before it
    // meets the first kept one from it.
    let out: Vec<Vec2> = (0..n)
        .map(|i| {
            let from = kept.iter().copied().find(|&k| k >= i).unwrap_or(kept[0]);
            let before = kept
                .iter()
                .copied()
                .rev()
                .find(|&k| k < from)
                .unwrap_or(*kept.last().unwrap());
            meet(before, from)
        })
        .collect();
    (area(&out) > area(polygon) * 0.25).then_some(out)
}

/// A block from `back` (on the piece's face) out to `front` (`out` from
/// it): its sides and front, each flat, textured as the skin is. Its back
/// lies on the skin's face, unseen, so it's left out.
fn frustum(body: &mut Body, piece: &Piece, back: &[Vec2], front: &[Vec2], out: f32) {
    let at = |p: Vec2, t: f32| -> Vec3 { piece.at(p.x, p.y, t) };
    let near: Vec<Vec3> = back.iter().map(|&p| at(p, 0.0)).collect();
    let far: Vec<Vec3> = front.iter().map(|&p| at(p, out)).collect();
    let n = near.len();
    let mut faces: Vec<Vec<Vec3>> = (0..n)
        .map(|i| {
            let j = (i + 1) % n;
            vec![near[i], near[j], far[j], far[i]]
        })
        .collect();
    let corners = near.iter().chain(&far).copied().collect();
    faces.push(far);
    let first = body.uvs.len();
    solid(body, piece, faces, corners);
    // Every face's texture projected straight on from the front, as the
    // skin's is, a little in from the unit's edge: a side then shows the
    // brick's or stone's own edge, not whatever strip of the map its
    // depth happened to land on (bricks' sides showed dashes of mortar
    // and shadow along their joints, 2026-12-25).
    let middle = back.iter().copied().sum::<Vec2>() / back.len() as f32;
    for (uv, p) in body.uvs[first..].iter_mut().zip(&body.positions[first..]) {
        let p = Vec3::from(*p);
        let on = Vec2::new(p.dot(piece.u), p.y);
        let toward = middle - on;
        let on = on + toward.clamp_length_max(EDGE_PULL);
        *uv = [on.x / TILE_SIZE, -on.y / TILE_SIZE];
    }
}

/// How far in from a unit's edge its sides' texture is taken (2 mm).
const EDGE_PULL: f32 = 0.006;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_set_has_units_that_dont_overlap() {
        for set in [
            Units::Brick,
            Units::Fieldstone,
            Units::Concrete,
            Units::Ashlar,
            Units::Ledgestone,
            Units::ConcreteBlock,
            Units::PaintedBrick,
            Units::HalfTimber,
            Units::FishScale,
        ] {
            let shapes = set.shapes();
            assert!(shapes.len() >= 4, "{set:?}");
            // Each a convex outline, anticlockwise, about one copy of the
            // map (one over its edge carries on past it).
            for shape in shapes {
                assert!(area(shape) > 0.0, "{set:?}");
                for p in shape {
                    assert!(p.x > -1.0 && p.x < TILE_SIZE + 1.0, "{set:?} {p}");
                    assert!(p.y > -1.0 && p.y < TILE_SIZE + 1.0, "{set:?} {p}");
                }
            }
        }
        // Bricks are bricks: much wider than tall, about 23 by 6.5 cm.
        let (mut wide, mut tall) = (0.0, 0.0);
        for shape in Units::Brick.shapes() {
            let (lo, hi) = shape.iter().fold(
                (Vec2::splat(f32::MAX), Vec2::splat(f32::MIN)),
                |(lo, hi), &p| (lo.min(p), hi.max(p)),
            );
            wide += hi.x - lo.x;
            tall += hi.y - lo.y;
        }
        let count = Units::Brick.shapes().len() as f32;
        let (wide, tall) = (wide / count * 0.35, tall / count * 0.35);
        assert!(wide > 0.12 && wide < 0.3, "{wide} m");
        assert!(tall > 0.03 && tall < 0.09, "{tall} m");
    }

    #[test]
    fn the_traced_units_stand_where_the_colour_map_draws_them() {
        // Over a grid of points on one copy of the map, the ones inside a
        // brick or stone are darker than the mortar between them; laid a
        // quarter turned, they'd be as light as each other.
        let inside = |shapes: &[Vec<Vec2>], p: Vec2| {
            shapes.iter().any(|shape| {
                (0..shape.len()).all(|i| {
                    (shape[(i + 1) % shape.len()] - shape[i]).perp_dot(p - shape[i]) >= 0.0
                })
            })
        };
        // Each set's map where its units show (the colour map's mortar is
        // lighter; cut stone's and block's joints are darkest in their
        // occlusion, the rough-AO map's green), and by how much at least.
        let color = |bytes: &'static [u8], margin: f32| (bytes, None, margin);
        let occlusion = |bytes: &'static [u8], margin: f32| (bytes, Some(1), -margin);
        for (set, (bytes, channel, margin)) in [
            (
                Units::Brick,
                color(
                    include_bytes!("../../../../../../assets/finishes/brick_color.jpg"),
                    30.0,
                ),
            ),
            (
                Units::Fieldstone,
                color(
                    include_bytes!("../../../../../../assets/finishes/fieldstone_color.jpg"),
                    8.0,
                ),
            ),
            (
                Units::Ashlar,
                occlusion(
                    include_bytes!("../../../../../../assets/finishes/ashlar_rough_ao.jpg"),
                    4.0,
                ),
            ),
            (
                Units::Ledgestone,
                color(
                    include_bytes!("../../../../../../assets/finishes/ledgestone_color.jpg"),
                    -8.0,
                ),
            ),
            (
                Units::ConcreteBlock,
                occlusion(
                    include_bytes!("../../../../../../assets/finishes/concrete_block_rough_ao.jpg"),
                    4.0,
                ),
            ),
            (
                Units::PaintedBrick,
                // The paint fills the joints: only their hollow shows.
                occlusion(
                    include_bytes!("../../../../../../assets/finishes/painted_brick_rough_ao.jpg"),
                    4.0,
                ),
            ),
            (
                // Dark timbers on pale plaster.
                Units::HalfTimber,
                color(
                    include_bytes!("../../../../../../assets/finishes/half_timber_color.jpg"),
                    30.0,
                ),
            ),
            (
                Units::FishScale,
                occlusion(
                    include_bytes!(
                        "../../../../../../assets/finishes/fish_scale_shingles_rough_ao.jpg"
                    ),
                    4.0,
                ),
            ),
        ] {
            let image = image::load_from_memory(bytes).unwrap();
            let map = match channel {
                Some(c) => {
                    let rgb = image.to_rgb8();
                    image::GrayImage::from_fn(rgb.width(), rgb.height(), |x, y| {
                        image::Luma([rgb.get_pixel(x, y)[c]])
                    })
                }
                None => image.to_luma8(),
            };
            let (w, h) = map.dimensions();
            // Half a unit's height: moved up that far, the bed joints fall
            // across the middle of the units.
            let mut tall: Vec<f32> = set
                .shapes()
                .iter()
                .map(|shape| {
                    let ys = shape.iter().map(|p| p.y);
                    ys.clone().fold(f32::MIN, f32::max) - ys.fold(f32::MAX, f32::min)
                })
                .collect();
            tall.sort_by(f32::total_cmp);
            let half = tall[tall.len() / 2] / 2.0;
            let mean = |turned: bool, up: f32| {
                let (mut on, mut off) = ((0.0, 0), (0.0, 0));
                for row in 0..128 {
                    for col in 0..128 {
                        // Across and up from the map's bottom left, its
                        // rows running down from the top.
                        let (x, y) = ((col as f32 + 0.5) / 16.0, (row as f32 + 0.5) / 16.0);
                        let p = if turned {
                            Vec2::new(y, TILE_SIZE - x)
                        } else {
                            Vec2::new(x, (y + up).rem_euclid(TILE_SIZE))
                        };
                        let pixel = map.get_pixel(
                            ((x / TILE_SIZE * w as f32) as u32).min(w - 1),
                            (((TILE_SIZE - y) / TILE_SIZE * h as f32) as u32).min(h - 1),
                        )[0] as f32;
                        let sum = if inside(set.shapes(), p) {
                            &mut on
                        } else {
                            &mut off
                        };
                        sum.0 += pixel;
                        sum.1 += 1;
                    }
                }
                (on.0 / on.1 as f32, off.0 / off.1 as f32)
            };
            // `margin` below 0: the units are the lighter.
            let (unit, mortar) = mean(false, 0.0);
            let straight = (mortar - unit) * margin.signum();
            assert!(
                straight > margin.abs(),
                "{set:?}: units {unit}, mortar {mortar}"
            );
            // Turned, they miss: no difference to speak of. Blocks in a
            // grid still land on blocks turned, so for them moved up half a
            // block, a quarter of the difference at most.
            let (unit, mortar) = mean(true, 0.0);
            let turned = (mortar - unit).abs();
            let (unit, mortar) = mean(false, half);
            let moved = (mortar - unit) * margin.signum();
            assert!(
                turned < margin.abs() || moved < 0.25 * straight,
                "{set:?} turned: {turned}, moved: {moved} (straight {straight})"
            );
        }
    }

    #[test]
    fn bricks_stand_out_of_a_piece_and_stop_at_its_edges() {
        // A piece 4 across (from 1 to 5) and 2 up (0.2 to 2.2), its face
        // 3 out along z.
        let piece = Piece {
            u: Vec3::X,
            n: Vec3::Z,
            from: 1.0,
            to: 5.0,
            low: 0.2,
            high: 2.2,
            out: 3.0,
            cuts: Vec::new(),
        };
        let mut bodies = BTreeMap::new();
        lay(&mut bodies, None, &piece, Units::Brick, (0.03, 0.008));
        let body = bodies.remove(&(0, 0)).unwrap_or_default();
        // About 1 m² (1.4 by 0.7 m) of brick wall, at 60 to 100 bricks a
        // m².
        assert!(
            body.pieces.len() > 50 && body.pieces.len() < 120,
            "{}",
            body.pieces.len()
        );
        for p in &body.positions {
            let p = Vec3::from(*p);
            assert!(p.x >= 1.0 - 1e-4 && p.x <= 5.0 + 1e-4, "{p}");
            assert!(p.y >= 0.2 - 1e-4 && p.y <= 2.2 + 1e-4, "{p}");
            assert!(p.z >= 3.0 - 1e-4 && p.z <= 3.03 + 1e-4, "{p}");
        }
        // Whole bricks have a bevelled front: some corners out front sit
        // in from every edge of the piece, and some at the edges are cut
        // straight there.
        assert!(
            body.positions
                .iter()
                .any(|p| (p[0] - 1.0).abs() < 1e-4 && (p[2] - 3.03).abs() < 1e-4)
        );
    }

    #[test]
    fn an_inset_moves_every_side_in_by_the_same_amount() {
        let square = [
            Vec2::new(0.0, 0.0),
            Vec2::new(2.0, 0.0),
            Vec2::new(2.0, 1.0),
            Vec2::new(0.0, 1.0),
        ];
        let inner = inset(&square, 0.1).unwrap();
        assert!(inner[0].distance(Vec2::new(0.1, 0.1)) < 1e-5, "{inner:?}");
        assert!(inner[2].distance(Vec2::new(1.9, 0.9)) < 1e-5, "{inner:?}");
        // Too far in for what's there: none.
        assert!(inset(&square, 0.45).is_none());
    }

    /// Whether `polygon` turns left at every corner (a repeated corner
    /// counts as no turn).
    fn convex(polygon: &[Vec2]) -> bool {
        let n = polygon.len();
        (0..n).all(|i| {
            let (a, b, c) = (polygon[i], polygon[(i + 1) % n], polygon[(i + 2) % n]);
            (b - a).perp_dot(c - b) >= -1e-5
        })
    }

    #[test]
    fn a_bevelled_front_never_folds_over_itself_even_past_short_sides() {
        // A stone with a side much shorter than its bevel eats: that side
        // closes up to a point rather than crossing over.
        let stone = [
            Vec2::new(0.0, 0.0),
            Vec2::new(1.0, 0.0),
            Vec2::new(1.02, 0.01),
            Vec2::new(1.0, 1.0),
            Vec2::new(0.0, 1.0),
        ];
        let front = inset(&stone, 0.1).unwrap();
        assert_eq!(front.len(), stone.len());
        assert!(convex(&front), "{front:?}");
        // Every traced unit's front, likewise, and inside its foot.
        for (set, bevel) in [
            (Units::Brick, 0.008),
            (Units::Fieldstone, 0.035),
            (Units::Concrete, 0.006),
        ] {
            for shape in set.shapes() {
                let Some(front) = inset(shape, bevel) else {
                    continue;
                };
                assert!(convex(&front), "{set:?} {shape:?} -> {front:?}");
                let n = shape.len();
                assert!(front.iter().all(|&p| {
                    (0..n).all(|i| (shape[(i + 1) % n] - shape[i]).perp_dot(p - shape[i]) >= -1e-4)
                }));
            }
        }
    }
}
