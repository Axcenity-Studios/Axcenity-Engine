//! The ferry and its slip collide as pieces a person can walk over (a
//! car deck, stair steps, a passenger deck, ramps), never as one hull
//! round the whole thing.

use super::super::casings::CASING_TOP;
use super::super::upper::upper;
use super::super::{FERRY_DEPTH, FERRY_LENGTH, car_ferry, docked_ferry, ferry_slip};
use axcenity_assets::Model;

use crate::street_kit::m;

/// Each of `model`'s pieces' lowest and highest corners, in units, in
/// the space it was made in (a model's are in a box 1 across about its
/// middle, as its faces are).
fn bounds(model: &Model) -> Vec<([f32; 3], [f32; 3])> {
    let (c, s) = (model.center, model.size);
    model
        .collision
        .iter()
        .map(|piece| {
            piece
                .iter()
                .fold(([f32::MAX; 3], [f32::MIN; 3]), |(lo, hi), p| {
                    let p = [0, 1, 2].map(|k| p[k] * s[k] + c[k]);
                    (
                        [lo[0].min(p[0]), lo[1].min(p[1]), lo[2].min(p[2])],
                        [hi[0].max(p[0]), hi[1].max(p[1]), hi[2].max(p[2])],
                    )
                })
        })
        .collect()
}

#[test]
fn a_docked_ferry_collides_as_its_decks_and_walls_never_as_one_hull_round_it() {
    let model = docked_ferry([true, false]).model().unwrap();
    assert!(!model.collision.is_empty());
    let pieces = bounds(&model);
    // None reaches along more than half the ship.
    let half = m(FERRY_LENGTH / 2.0) as f32;
    for (lo, hi) in &pieces {
        assert!(hi[0] - lo[0] < half, "{lo:?} {hi:?}");
    }
    // The car deck is solid under its middle at its height, and so is the
    // passenger deck over it.
    let stands = |y: f64| {
        let y = m(y) as f32;
        pieces.iter().any(|(lo, hi)| {
            lo[0] <= 0.0 && hi[0] >= 0.0 && lo[2] <= 0.0 && hi[2] >= 0.0 && (hi[1] - y).abs() < 0.05
        })
    };
    assert!(stands(FERRY_DEPTH), "car deck");
    assert!(stands(FERRY_DEPTH + CASING_TOP), "passenger deck");
}

#[test]
fn a_raised_ramp_is_solid_and_a_let_down_one_is_out_of_the_way() {
    let at_sea = car_ferry().model().unwrap().collision.len();
    let docked = docked_ferry([true, false]).model().unwrap().collision.len();
    let both = docked_ferry([true, true]).model().unwrap().collision.len();
    assert_eq!(at_sea, docked + 1);
    assert_eq!(docked, both + 1);
}

#[test]
fn its_stairs_climb_from_the_car_deck_to_the_passenger_deck_a_step_at_a_time() {
    let deck = FERRY_DEPTH;
    let made = upper(deck);
    assert!(!made.steps.is_empty());
    for out in [-1.0, 1.0] {
        let mut tops: Vec<f64> = made
            .steps
            .iter()
            .filter(|(low, _)| low.x * out > 0.0)
            .map(|(_, high)| high.y)
            .collect();
        tops.sort_by(f64::total_cmp);
        assert!(tops.len() > 10, "{out}");
        // From a step's height over the deck to the passenger deck, each
        // rise less than a person steps up without trying (1 unit).
        let mut last = deck;
        for top in tops.iter().copied().chain([deck + CASING_TOP]) {
            assert!(
                top - last < 0.35 && top >= last - 1e-9,
                "{out}: {last} -> {top}"
            );
            last = top;
        }
    }
}

#[test]
fn a_slip_collides_as_its_approach_ramp_and_apron() {
    let model = ferry_slip(2.0).model().unwrap();
    let pieces = bounds(&model);
    assert!(pieces.len() >= 4, "{}", pieces.len());
    // Something to stand on at the hinge, at the quay's height, and past
    // the ramp's far end (its apron), lower down: as low as the ramp's tip
    // drops to a ferry's car deck over water 2 m under the quay.
    let under = |x: f32| {
        pieces
            .iter()
            .filter(|(lo, hi)| lo[0] <= x && hi[0] >= x && lo[2] <= 0.0 && hi[2] >= 0.0)
            .map(|(_, hi)| hi[1])
            .fold(f32::MIN, f32::max)
    };
    assert!(under(0.5).abs() < 0.2, "{}", under(0.5));
    let tip = under(m(23.0) as f32);
    let drop = m(super::super::slip::tip_drop(2.0)) as f32;
    assert!(drop > 1.0 && (tip + drop).abs() < 0.05, "{tip} {drop}");
}
