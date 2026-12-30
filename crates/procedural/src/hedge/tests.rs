use glam::Vec3;

use super::*;

fn privet() -> HedgeRecipe {
    HedgeRecipe::default()
}

const GARDEN: Vec3 = Vec3::new(12.0, 4.0, 2.5);

#[test]
fn the_same_recipe_on_the_same_box_gives_the_same_hedge() {
    let a = generate(&privet(), GARDEN);
    let b = generate(&privet(), GARDEN);
    assert_eq!(a.pieces, b.pieces);
    let other = generate(
        &HedgeRecipe {
            seed: 2,
            ..privet()
        },
        GARDEN,
    );
    assert_ne!(a.pieces, other.pieces);
}

#[test]
fn a_hedge_fills_its_box_and_stands_on_the_ground() {
    for look in HedgeLook::ALL {
        let hedge = generate(&HedgeRecipe { look, ..privet() }, GARDEN);
        let (low, high) = hedge.bounds().unwrap();
        // A grown-out shoot stands out 1.6 sprigs, over a bulge.
        let margin = look.shape().sprig * 2.1 + 0.2;
        for axis in 0..3 {
            let (lo, hi) = if axis == 1 {
                (0.0, GARDEN.y)
            } else {
                (-GARDEN[axis] / 2.0, GARDEN[axis] / 2.0)
            };
            assert!(
                low[axis] > lo - margin && low[axis] < lo + margin,
                "{look:?} low {low}"
            );
            assert!(
                high[axis] < hi + margin && high[axis] > hi - margin,
                "{look:?} high {high}"
            );
        }
        // Its shell meets the ground: the sprigs at the foot sink in, no
        // more than a little below it.
        assert!(low.y > -0.15, "{look:?} reaches {} under the ground", low.y);
    }
}

#[test]
fn a_long_hedge_comes_in_pieces_and_each_copy_is_simpler() {
    let hedge = generate(&privet(), GARDEN);
    assert_eq!(hedge.pieces.len(), 2);
    for piece in &hedge.pieces {
        assert_eq!(piece.levels.len(), 3);
        assert!(piece.triangles(0) > piece.triangles(1));
        assert!(piece.triangles(1) > piece.triangles(2));
    }
    // A garden hedge 4 m long and 1.4 m high stays light up close.
    let full = hedge.triangles(0);
    assert!(full < 40_000, "{full} triangles");
    assert!(hedge.sprigs > 500, "{} sprigs", hedge.sprigs);
}

#[test]
fn every_sprig_and_the_shell_face_out() {
    for look in HedgeLook::ALL {
        for seed in [1, 2, 3, 9] {
            shell_faces_out(look, seed);
        }
    }
}

fn shell_faces_out(look: HedgeLook, seed: u32) {
    let recipe = HedgeRecipe {
        look,
        seed,
        growth: 1.0,
        ..privet()
    };
    let hedge = generate(&recipe, GARDEN);
    for piece in &hedge.pieces {
        let (inside, _) = &piece.levels[0];
        let mut wrong = 0;
        let all = inside
            .indices
            .iter()
            .chain(&inside.sides)
            .chain(&inside.deep);
        let all: Vec<u32> = all.copied().collect();
        for tri in all.chunks(3) {
            let p = [tri[0], tri[1], tri[2]].map(|k| Vec3::from(inside.positions[k as usize]));
            let facing = (p[1] - p[0]).cross(p[2] - p[0]);
            let centre = (p[0] + p[1] + p[2]) / 3.0;
            // Outward from a box well inside the hedge.
            let inner = Vec3::new(GARDEN.x / 2.0 - 1.0, GARDEN.y - 1.0, GARDEN.z / 2.0 - 0.6);
            let away = centre - centre.clamp(Vec3::new(-inner.x, 1.0, -inner.z), inner);
            if facing.dot(away) < 0.0 {
                wrong += 1;
            }
        }
        // Not one: a triangle turned in is a hole to the sky.
        assert_eq!(
            wrong,
            0,
            "{look:?} seed {seed}: {wrong} of {} face in",
            inside.triangles()
        );
    }
}

#[test]
fn a_recipe_keeps_its_settings_through_its_file() {
    let recipe = HedgeRecipe {
        look: HedgeLook::Yew,
        seed: 9,
        growth: 0.8,
        round: 0.6,
        ..HedgeRecipe::default()
    };
    let back = HedgeRecipe::from_json(&recipe.to_json()).unwrap();
    assert_eq!(back, recipe);
    let newer = recipe.to_json().replace("\"format\": 1", "\"format\": 99");
    assert!(HedgeRecipe::from_json(&newer).is_err());
}

/// A curve through `points`, straight between them (sharp corners).
fn straight_line(points: &[[f32; 3]], closed: bool) -> axcenity_core::spline::SplineCurve {
    let points: Vec<_> = points
        .iter()
        .map(|&[x, y, z]| axcenity_core::spline::ControlPoint {
            mode: axcenity_core::spline::TangentMode::Linear,
            ..axcenity_core::spline::ControlPoint::at(axcenity_core::Vector3::new(x, y, z))
        })
        .collect();
    axcenity_core::spline::SplineCurve::new(&points, closed).unwrap()
}

/// Every corner of every piece's full copy, in the world.
fn corners(pieces: &[PlacedPiece]) -> Vec<Vec3> {
    pieces
        .iter()
        .flat_map(|placed| {
            let (inside, leaves) = &placed.piece.levels[0];
            inside
                .positions
                .iter()
                .chain(&leaves.positions)
                .map(move |&p| Vec3::from(p) + placed.origin)
        })
        .collect()
}

#[test]
fn a_hedge_along_a_corner_fills_the_corner_and_ends_square() {
    // An L: 12 units along X, then 8 along Z, 2.5 wide.
    let curve = straight_line(
        &[[0.0, 0.0, 0.0], [12.0, 0.0, 0.0], [12.0, 0.0, 8.0]],
        false,
    );
    let pieces = along(&curve, &privet(), 4.0, 2.5, &|_| Some(0.0));
    assert!(
        pieces.len() >= 3,
        "the two runs in pieces: {}",
        pieces.len()
    );
    let corners = corners(&pieces);
    // Something near the outer corner's point (12 + 1.25, -1.25), at
    // half height: the corner is full, not cut off.
    let outer = Vec3::new(13.25, 2.0, -1.25);
    let nearest = corners
        .iter()
        .map(|p| p.distance(outer))
        .fold(f32::INFINITY, f32::min);
    assert!(
        nearest < 0.5,
        "the outer corner is filled: nearest {nearest}"
    );
    // Nothing reaches past the ends, but for its sprigs.
    let margin = privet().look.shape().sprig * 2.1 + 0.2;
    for p in &corners {
        assert!(p.x > -margin && p.x < 13.25 + margin, "{p}");
        assert!(p.z > -1.25 - margin && p.z < 8.0 + margin, "{p}");
        assert!(p.y > -0.4 && p.y < 4.0 + margin, "{p}");
    }
    // Neither run's shell stands out of the other's outer side at the
    // corner (it would show as a dark crack where it stops): no further
    // out than the bulges reach.
    let form = shell::Form::new(&privet(), Vec3::new(10.0, 4.0, 2.5));
    let bulge = form.most_bulge() + 0.01;
    for placed in &pieces {
        for &p in &placed.piece.levels[0].0.positions {
            let p = Vec3::from(p) + placed.origin;
            assert!(p.x < 13.25 + bulge && p.z > -1.25 - bulge, "{p} stands out");
        }
    }
}

#[test]
fn a_hedge_follows_the_ground_up_a_slope() {
    let curve = straight_line(&[[0.0, 0.0, 0.0], [20.0, 0.0, 0.0]], false);
    // The ground climbs 1 in 4 along X; the curve stays level.
    let pieces = along(&curve, &privet(), 4.0, 2.5, &|p: Vec3| Some(p.x / 4.0));
    let corners = corners(&pieces);
    for x in [2.0, 10.0, 18.0] {
        let low = corners
            .iter()
            .filter(|p| (p.x - x).abs() < 0.5)
            .map(|p| p.y)
            .fold(f32::INFINITY, f32::min);
        let ground = x / 4.0;
        assert!(
            (low - ground).abs() < 0.5,
            "its foot at x {x} is {low}, the ground {ground}"
        );
    }
}

#[test]
fn a_closed_hedge_round_a_square_has_no_gap() {
    let curve = straight_line(
        &[
            [0.0, 0.0, 0.0],
            [10.0, 0.0, 0.0],
            [10.0, 0.0, 10.0],
            [0.0, 0.0, 10.0],
        ],
        true,
    );
    let pieces = along(&curve, &privet(), 3.0, 2.0, &|_| Some(0.0));
    let corners = corners(&pieces);
    // Every outer corner is full.
    for outer in [[-1.0, -1.0], [11.0, -1.0], [11.0, 11.0], [-1.0, 11.0]] {
        let at = Vec3::new(outer[0], 1.5, outer[1]);
        let nearest = corners
            .iter()
            .map(|p| p.distance(at))
            .fold(f32::INFINITY, f32::min);
        assert!(nearest < 0.5, "corner {outer:?}: nearest {nearest}");
    }
}

#[test]
fn a_simpler_copy_is_one_draw_in_the_far_atlas() {
    for look in HedgeLook::ALL {
        let recipe = HedgeRecipe { look, ..privet() };
        let hedge = generate(&recipe, GARDEN);
        let objects = hedge.pieces[0].objects(look, Vec3::ZERO);
        assert!(
            objects[0].1.len() >= 3,
            "{look:?}: the full copy keeps its materials"
        );
        for (name, primitives) in &objects[1..] {
            assert_eq!(primitives.len(), 1, "{look:?} {name}: one draw");
            let primitive = &primitives[0];
            assert_eq!(primitive.material.name, look.far_material());
            for uv in &primitive.uvs {
                assert!(
                    uv.iter().all(|c| (0.0..=1.0).contains(c)),
                    "{look:?} {name}: {uv:?} is in the atlas"
                );
            }
        }
    }
}

#[test]
fn topiary_fills_its_size_and_its_shell_faces_out_from_its_axis() {
    let box_ = HedgeRecipe {
        look: HedgeLook::Boxwood,
        ..privet()
    };
    for (shape, size, clear) in [
        (Topiary::Ball, Vec3::new(2.0, 1.9, 2.0), 0.0),
        (Topiary::Cone, Vec3::new(1.6, 3.4, 1.6), 0.0),
        (
            Topiary::Spiral { turns: 3.5 },
            Vec3::new(1.7, 4.3, 1.7),
            0.0,
        ),
        (Topiary::Ball, Vec3::new(1.3, 1.2, 1.3), 2.3),
    ] {
        let hedge = topiary(&box_, shape, size, clear);
        let [piece] = &hedge.pieces[..] else {
            panic!("{shape:?}: one piece");
        };
        assert_eq!(piece.levels.len(), 3);
        assert!(piece.triangles(0) > piece.triangles(2));
        let (low, high) = hedge.bounds().unwrap();
        let margin = HedgeLook::Boxwood.shape().sprig * 2.1 + 0.2;
        assert!(low.y > -0.15 && low.y < 0.2, "{shape:?} foot {low}");
        assert!(
            (high.y - (clear + size.y)).abs() < margin,
            "{shape:?} top {high}"
        );
        for axis in [0, 2] {
            assert!(
                (high[axis] - size[axis] / 2.0).abs() < margin,
                "{shape:?} {high}"
            );
            assert!(
                (low[axis] + size[axis] / 2.0).abs() < margin,
                "{shape:?} {low}"
            );
        }
        // A standard and a spiral have a stem; a ball and a cone don't.
        let stemmed = clear > 0.0 || matches!(shape, Topiary::Spiral { .. });
        assert_eq!(piece.stem.is_some(), stemmed, "{shape:?}");
        // Every shell triangle faces away from the solid's axis (out of a
        // ball: from its centre), or it's a hole to the sky.
        let (inside, _) = &piece.levels[0];
        let all: Vec<u32> = inside
            .indices
            .iter()
            .chain(&inside.sides)
            .chain(&inside.deep)
            .copied()
            .collect();
        let middle = clear + size.y / 2.0;
        let mut wrong = 0;
        for tri in all.chunks(3) {
            let p = [tri[0], tri[1], tri[2]].map(|k| Vec3::from(inside.positions[k as usize]));
            let facing = (p[1] - p[0]).cross(p[2] - p[0]);
            let centre = (p[0] + p[1] + p[2]) / 3.0;
            // A cone's tip is rounded: there the way out is up.
            let tip = centre.y > clear + size.y * 0.92;
            let away = match shape {
                Topiary::Ball => centre - Vec3::new(0.0, middle, 0.0),
                _ if tip => Vec3::Y,
                _ => Vec3::new(centre.x, 0.0, centre.z),
            };
            // A spiral's groove sides face along the groove, across the
            // axis's way out: only its ribbon's outer face is checked.
            let ribbon = size.x / 2.0 * (1.0 - (centre.y - clear) / size.y);
            if matches!(shape, Topiary::Spiral { .. })
                && Vec3::new(centre.x, 0.0, centre.z).length() < 0.75 * ribbon
            {
                continue;
            }
            if facing.dot(away) < 0.0 {
                wrong += 1;
            }
        }
        let share = wrong as f32 / inside.triangles() as f32;
        assert!(
            share < 0.02,
            "{shape:?}: {wrong} of {} face in",
            inside.triangles()
        );
    }
}
