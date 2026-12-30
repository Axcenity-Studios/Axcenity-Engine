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
        let margin = look.shape().sprig * 1.3 + 0.2;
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
    let hedge = generate(&privet(), GARDEN);
    let middle = Vec3::new(0.0, GARDEN.y / 2.0, 0.0);
    for piece in &hedge.pieces {
        let (inside, _) = &piece.levels[0];
        let mut wrong = 0;
        for tri in inside.indices.chunks(3) {
            let p = [tri[0], tri[1], tri[2]].map(|k| Vec3::from(inside.positions[k as usize]));
            let facing = (p[1] - p[0]).cross(p[2] - p[0]);
            let centre = (p[0] + p[1] + p[2]) / 3.0;
            // Outward from the middle line of the hedge.
            let away = centre - Vec3::new(centre.x.clamp(-5.0, 5.0), middle.y.min(centre.y), 0.0);
            if facing.dot(away) < 0.0 {
                wrong += 1;
            }
        }
        assert!(
            wrong * 50 < inside.triangles(),
            "{wrong} of {} face in",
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
