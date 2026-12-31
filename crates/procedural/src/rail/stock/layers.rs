//! A car is drawn as four models, so a train far away costs what it
//! shows: its body (shell, windows, trim, roof and what stands on it),
//! what hangs under it (its frame and equipment; the couplers stay on
//! the body, whose ends they are), its saloon's fittings
//! (seats, poles, racks, notices), drawn only near, and its finest pieces
//! outside (wire-thin seams, guards, pipes), drawn only a little further.
//! The body and the gear under it are each small enough to get simpler
//! copies for far away (`axcenity_assets`'s `RUNTIME_COPIES_MOST`). Its
//! two bogies (frames, wheels, springs, discs) are a model of their own
//! (`Layer::Bogie`), each turned to the track under it as a real bogie
//! pivots under its car.

use axcenity_assets::{Model, Primitive};

use crate::street_kit::{Fixture, m};

use super::Stock;

/// Which of a car's models a part goes in.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Layer {
    Body,
    Under,
    Inside,
    Near,
    /// A bogie: its own MeshPart, turned to the track under it, not one
    /// of the car's models ([`Stock::bogie`]).
    Bogie,
}

/// How far away (units) a car's saloon fittings are still drawn: past
/// this they're too small through the windows to make out.
pub const INSIDE_DRAWN_WITHIN: f32 = m(40.0) as f32;
/// How far away (units) a car's finest outside pieces are still drawn.
pub const NEAR_DRAWN_WITHIN: f32 = m(70.0) as f32;

impl Layer {
    /// Every layer of a car's own models, the body first (it holds the
    /// car's collision); its bogies are models of their own.
    pub const ALL: [Layer; 4] = [Layer::Body, Layer::Under, Layer::Inside, Layer::Near];

    /// The layer the part named `name` goes in.
    pub fn of(name: &str) -> Layer {
        match name {
            "CarBogies" | "CarBogieGear" | "CarWheels" | "CarAirSprings" | "CarBrakeDiscs"
            | "CarSprings" | "CarPipes" => Layer::Bogie,
            "CarFrames" | "CarEquipment" | "CarEquipmentPale" | "CarEquipmentBlack" => Layer::Under,
            "CarSeats"
            | "CarSeatShells"
            | "CarArmRests"
            | "CarSeatFrames"
            | "CarSeatHandles"
            | "CarGrabPoles"
            | "CarPoleFittings"
            | "CarLuggageRacks"
            | "CarLuggageStacks"
            | "CarRackLights"
            | "CarScreens"
            | "CarCards"
            | "CarNotices"
            | "CarNoticeFrames"
            | "CarDisplays"
            | "CarAccessSigns"
            | "CarWheelchairSpaces"
            | "CarKickStrips"
            | "CarKickPlates"
            | "CarCeilingVents" => Layer::Inside,
            "CarFanGuards" | "CarRoofSeams" | "CarKitSeams" | "CarCabSeams" | "CarHandles"
            | "CarUnderPipes" => Layer::Near,
            _ => Layer::Body,
        }
    }

    /// How far away (units) its model is drawn: 0 at any distance.
    pub fn drawn_within(self) -> f32 {
        match self {
            Layer::Inside => INSIDE_DRAWN_WITHIN,
            Layer::Near => NEAR_DRAWN_WITHIN,
            Layer::Body | Layer::Under | Layer::Bogie => 0.0,
        }
    }
}

/// How many simpler copies a model is drawn with far away (the
/// renderer's levels past the full one).
const COPIES: usize = 3;

/// The first of a car model's simpler copies (1 the nearest) the part
/// named `name` is left out of, if any: trim, fittings and the saloon's
/// shell, too small to make out far away, which are boxes and tubes the
/// simplifier can't make any simpler.
pub fn left_out_from(name: &str) -> Option<usize> {
    match name {
        // Gone from the first copy: small trim on the body and the bogies,
        // the saloon seen through the windows, a door's rubbers.
        "CarTrim" | "CarWindowSurrounds" | "CarRoofGrilles" | "CarExhausts" | "CarAerials"
        | "CarRoofVents" | "CarRainStrips" | "CarSteps" | "CarStepEdges" | "CarWipers"
        | "CarSigns" | "CarDoorEdges" | "CarEndDoors" | "CarEndDoorGlass" | "CarCeilings"
        | "CarFloors" | "CarVestibuleFloors" | "CarCeilingLights" | "CarPanelJoints"
        | "CarInteriors" | "CarWindowCorners" | "CarWindowRubbers" | "CarFaceHandles"
        | "CarFaceRubbers" | "CarWallJoints" | "CarFlutes" | "CarBulkheads"
        | "CarEndDoorFrames" | "CarAisles" | "CarEndSigns" | "CarBogieGear" | "CarDoorRubber"
        | "CarDoorRubbers" | "CarDarkGlass" | "CarDoorways" | "CarCouplers" | "CarBrakeDiscs"
        | "CarSprings" | "CarPipes" | "CarCabDesks" | "CarCabDeskTops" | "CarCabScreens"
        | "CarCabSeats" | "CarCabBlinds" | "CarFaceRecesses" => Some(1),
        // Gone from the second: what still shapes the car a little further.
        "CarGangwayRubber" | "CarBellows" | "CarEquipment" | "CarEquipmentPale"
        | "CarRoofUnits" => Some(2),
        _ => None,
    }
}

/// Leaves each of `fixture`'s parts out of `model`'s simpler copies from
/// the one [`left_out_from`] says on, keeping it before that (its own
/// simpler copies, or itself where the simplifier left it whole).
/// `model` is `fixture`'s ([`Fixture::model`]): a primitive for each
/// part with triangles, in order.
pub fn thin_far(fixture: &Fixture, model: &mut Model) {
    let parts: Vec<_> = fixture
        .parts
        .iter()
        .filter(|part| !part.body.indices.is_empty())
        .collect();
    if parts.len() != model.primitives.len() {
        return;
    }
    for (part, primitive) in parts.iter().zip(&mut model.primitives) {
        let Some(from) = left_out_from(part.name) else {
            continue;
        };
        let mut copies = std::mem::take(&mut primitive.lods);
        copies.truncate(from - 1);
        while copies.len() < from - 1 {
            let last = copies.last().unwrap_or(primitive);
            copies.push(copy_of(last));
        }
        while copies.len() < COPIES {
            copies.push(crate::nothing(primitive));
        }
        primitive.lods = copies;
    }
}

/// The same triangles as `primitive`, as a copy of their own.
fn copy_of(primitive: &Primitive) -> Primitive {
    let mut copy = Primitive::new(
        primitive.positions.clone(),
        primitive.normals.clone(),
        primitive.uvs.clone(),
        primitive.indices.clone(),
        primitive.material.clone(),
    );
    copy.tangents = primitive.tangents.clone();
    copy
}

impl Stock {
    /// The parts of a car (see [`Stock::car`]) that go in `layer`.
    pub fn car_layer(self, cab: bool, layer: Layer) -> Fixture {
        let mut car = self.car(cab);
        car.parts.retain(|part| Layer::of(part.name) == layer);
        car
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The triangles `fixture`'s model draws at simpler copy `level` (0
    /// the full model), thinned as a train's are.
    fn drawn_at(fixture: &Fixture, level: usize) -> usize {
        let Some(mut model) = fixture.model() else {
            return 0;
        };
        thin_far(fixture, &mut model);
        model
            .primitives
            .iter()
            .map(|p| match level {
                0 => p.indices.len() / 3,
                _ => {
                    p.lods
                        .get(level - 1)
                        .map_or(p.indices.len(), |c| c.indices.len())
                        / 3
                }
            })
            .sum()
    }

    #[test]
    fn a_car_far_away_draws_a_small_share_of_its_triangles() {
        for stock in [Stock::Regional, Stock::Metro] {
            let leaf = stock.door_leaf();
            let leaves = 4 * stock.sizes().doorways.len();
            // At the first simpler copy (as from about 100 m): the body,
            // what's under it and its door leaves, the saloon and the
            // finest pieces no longer drawn.
            let far = drawn_at(&stock.car_layer(true, Layer::Body), 1)
                + drawn_at(&stock.car_layer(true, Layer::Under), 1)
                + 2 * drawn_at(&stock.bogie(true), 1)
                + leaves * drawn_at(&leaf, 1);
            // Close by: every layer and every seat (MeshParts of their
            // own) in full.
            let seats: usize = stock
                .seat_places()
                .iter()
                .map(|place| {
                    drawn_at(
                        &stock.seat(place.which, place.side, super::super::SeatDetail::Fine),
                        0,
                    )
                })
                .sum();
            let near: usize = seats
                + 2 * drawn_at(&stock.bogie(true), 0)
                + Layer::ALL
                    .iter()
                    .map(|&layer| drawn_at(&stock.car_layer(true, layer), 0))
                    .sum::<usize>();
            assert!(far < 16_000, "{stock:?}: {far} of {near}");
            // (A fifth at most: the seats, close by the biggest share,
            // are light models of their own since 2026-12-30.)
            assert!(far * 5 < near, "{stock:?}: {far} of {near}");
        }
    }

    #[test]
    fn every_part_of_a_car_goes_in_one_layer_and_the_body_keeps_its_collision() {
        let car = Stock::Regional.car(true);
        let total: usize = Layer::ALL
            .iter()
            .chain(&[Layer::Bogie])
            .map(|&layer| Stock::Regional.car_layer(true, layer).parts.len())
            .sum();
        assert_eq!(total, car.parts.len());
        let body = Stock::Regional.car_layer(true, Layer::Body);
        assert!(body.parts.iter().any(|part| part.collides));
        for layer in [Layer::Under, Layer::Inside, Layer::Near, Layer::Bogie] {
            let parts = Stock::Regional.car_layer(true, layer).parts;
            assert!(parts.iter().all(|part| !part.collides), "{layer:?}");
        }
        assert!(Layer::Inside.drawn_within() < Layer::Near.drawn_within());
    }
}
