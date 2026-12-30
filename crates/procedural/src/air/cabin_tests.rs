use glam::DVec3;

use super::airliner::{BODY_Y, fuselage_at, round_point};
use super::airliner_skin::EXIT_TOP;
use super::cabin::*;
use super::cabin_build::{solids, unit_door};
use crate::fittings::{KNEE, KNEE_HEIGHT, knee_clear};

/// Whether the boxes `a` and `b` overlap by more than a millimetre.
fn overlaps(a: Solid, b: Solid) -> bool {
    let e = 1e-3;
    (0..3).all(|k| a.0[k] < b.1[k] - e && b.0[k] < a.1[k] - e)
}

/// The names of the solid things inside `space`.
fn in_the_way(space: Solid, except: Option<Solid>) -> Vec<(&'static str, Solid)> {
    solids(&cabin())
        .into_iter()
        .filter(|(_, s)| overlaps(*s, space) && Some(*s) != except)
        .collect()
}

#[test]
fn it_seats_six_across_in_a_full_single_aisle_cabin() {
    let cabin = cabin();
    let seats = cabin.rows.len() * 6;
    assert!((150..=180).contains(&seats), "{seats} seats");
    assert_eq!(cabin.rows.iter().filter(|r| r.exit).count(), 2);
    // Six seats either side of the aisle fit inside the walls at the
    // armrests.
    let outer = arm_middles()[3] + ARM / 2.0;
    for row in &cabin.rows {
        for z in [row.front(), row.back] {
            assert!(wall_at(z, FLOOR + ARM_HIGH) > outer + 0.05, "{z}");
        }
    }
}

#[test]
fn every_sitter_has_the_metro_cars_legroom() {
    let cabin = cabin();
    let solids: Vec<Solid> = solids(&cabin).into_iter().map(|(_, s)| s).collect();
    for pair in cabin.rows.windows(2) {
        assert!(pair[1].back - pair[0].back >= PITCH - 1e-9, "{pair:?}");
    }
    // A 95th-percentile sitter's knee clears everything ahead of it,
    // the seat in front included, by 5 cm.
    for row in &cabin.rows {
        for side in [-1.0, 1.0] {
            for x in seat_middles() {
                let knee = DVec3::new(side * x, FLOOR + KNEE_HEIGHT, row.hip() - KNEE);
                assert!(knee_clear(knee, &solids), "{row:?} {x}");
            }
        }
    }
}

#[test]
fn nothing_blocks_a_sitters_feet() {
    let cabin = cabin();
    for (k, row) in cabin.rows.iter().enumerate() {
        // From the cushion's front to under the seat ahead.
        let reach = k
            .checked_sub(1)
            .map_or(row.front() - 0.45, |k| cabin.rows[k].back - 0.3);
        for side in [-1.0, 1.0] {
            for x in seat_middles() {
                let feet = (
                    DVec3::new(side * x - 0.15, FLOOR + 0.02, reach),
                    DVec3::new(side * x + 0.15, FLOOR + 0.25, row.front()),
                );
                let found = in_the_way(feet, None);
                assert!(found.is_empty(), "{row:?} {x}: {found:?}");
            }
        }
    }
}

#[test]
fn the_aisle_is_clear_and_tall_from_the_cockpit_to_the_back_galley() {
    let cabin = cabin();
    let galley = cabin.units.last().unwrap();
    assert_eq!(galley.kind, Kind::Galley);
    let aisle = (
        DVec3::new(-AISLE + 0.005, FLOOR + 0.01, FRONT_WALL + 0.01),
        DVec3::new(AISLE - 0.005, FLOOR + 2.0, galley.z0 - 0.06),
    );
    let found = in_the_way(aisle, None);
    assert!(found.is_empty(), "{found:?}");
    // Two metres to stand in, all the way.
    const { assert!(CEILING > 2.0) };
    let mut z = FRONT_WALL;
    while z < galley.z0 {
        assert!(wall_at(z, FLOOR + 2.0) > AISLE, "{z}");
        z += 0.1;
    }
}

#[test]
fn each_door_and_overwing_exit_keeps_its_way_clear() {
    let cabin = cabin();
    for (from, to) in cabin.doors {
        let wall = wall_within(from, to, FLOOR + 0.5);
        let space = (
            DVec3::new(-wall, FLOOR + 0.01, from),
            DVec3::new(wall, FLOOR + 1.9, to),
        );
        let found = in_the_way(space, None);
        assert!(found.is_empty(), "door {from}: {found:?}");
    }
    // Each exit's way out from the aisle: 13 in (0.33 m) at the least,
    // as high as the exit.
    for (from, to) in cabin.exits {
        assert!(to - from >= 0.33);
        let middle = (from + to) / 2.0;
        for side in [-1.0, 1.0] {
            let wall = wall_within(from, to, BODY_Y + EXIT_TOP);
            let (a, b) = (side * AISLE, side * wall);
            let space = (
                DVec3::new(a.min(b), FLOOR + 0.01, middle - 0.165),
                DVec3::new(a.max(b), BODY_Y + EXIT_TOP, middle + 0.165),
            );
            let found = in_the_way(space, None);
            assert!(found.is_empty(), "exit {middle}: {found:?}");
        }
    }
}

#[test]
fn every_seat_is_under_a_bin_its_sitter_clears() {
    let cabin = cabin();
    let (from, to) = cabin.bins;
    for row in &cabin.rows {
        assert!(row.front() >= from && row.back <= to, "{row:?}");
        for x in seat_middles() {
            // A tall sitter's head: 0.97 m over the cushion, 0.16 m wide,
            // its top this far in front of the backrest.
            let (top, z) = (FLOOR + PAN_HIGH + 0.97, row.hip() - 0.1);
            let outer = x + 0.08;
            assert!(wall_at(z, top) > outer + 0.03, "{row:?} {x}");
            // The bins' undersides curve up from the wall to their lips:
            // under the head, at least 3 cm over it.
            assert!(
                x + 0.08 < BIN_IN || bin_under(outer) > top + 0.03,
                "{row:?} {x}"
            );
        }
    }
}

#[test]
fn galleys_have_room_to_work_and_lavatory_doors_open_onto_clear_floor() {
    let cabin = cabin();
    assert_eq!(
        cabin
            .units
            .iter()
            .filter(|u| u.kind == Kind::Galley)
            .count(),
        2
    );
    assert_eq!(
        cabin
            .units
            .iter()
            .filter(|u| u.kind == Kind::Lavatory)
            .count(),
        3
    );
    for unit in &cabin.units {
        let (middle, faces, wide) = unit_door(unit);
        let deep = match unit.kind {
            Kind::Galley => 0.76,
            Kind::Lavatory => 0.6,
        };
        let across = DVec3::Y.cross(faces) * (wide / 2.0);
        let (a, b) = (
            middle + across + DVec3::Y * 0.01 + faces * 0.05,
            middle - across + DVec3::Y * 1.8 + faces * deep,
        );
        let found = in_the_way((a.min(b), a.max(b)), None);
        assert!(found.is_empty(), "{unit:?}: {found:?}");
        assert!(wide >= 0.55, "{unit:?}");
    }
}

#[test]
fn the_cabin_stands_inside_the_skin_and_its_furniture_inside_the_walls() {
    let fixture = super::airliner();
    let inside = |name: &str| {
        [
            "AirlinerSeat",
            "AirlinerBins",
            "AirlinerCabinUnits",
            "AirlinerUnitDoors",
        ]
        .iter()
        .any(|p| name.starts_with(p))
    };
    let mut checked = 0;
    for part in &fixture.parts {
        let cabin = part.name.starts_with("AirlinerCabin")
            || part.name.starts_with("AirlinerSeat")
            || part.name.starts_with("AirlinerBins")
            || part.name.starts_with("AirlinerUnit")
            || part.name.starts_with("AirlinerGalley")
            || part.name == "AirlinerCockpitDoor";
        if !cabin {
            continue;
        }
        for p in &part.body.positions {
            let p = DVec3::from(p.map(f64::from)) * 0.35;
            checked += 1;
            // Never through the skin: at least 5 cm inside it.
            let (top, bottom, wide) = fuselage_at(p.z);
            let (middle, tall) = ((top + bottom) / 2.0, (top - bottom) / 2.0);
            let angle = (p.y - middle).atan2(p.x);
            let (sx, sy) = round_point(angle, wide - 0.05, tall - 0.05);
            let reach = DVec3::new(p.x, p.y - middle, 0.0).length();
            assert!(reach <= sx.hypot(sy) + 0.02, "{} {p}", part.name);
            if inside(part.name) && p.y > FLOOR + 0.001 {
                assert!(p.x.abs() <= wall_at(p.z, p.y) + 0.006, "{} {p}", part.name);
            }
        }
    }
    assert!(checked > 10_000, "{checked}");
}

#[test]
fn the_way_from_the_front_doors_to_the_cockpit_is_clear() {
    let cabin = cabin();
    // Between the front lavatory and galley, their doors and carts and
    // worktops too, up to the cockpit's door.
    let way = (
        DVec3::new(-COCKPIT_WAY + 0.005, FLOOR + 0.01, FRONT_WALL + 0.04),
        DVec3::new(COCKPIT_WAY - 0.005, FLOOR + 1.95, cabin.doors[0].0),
    );
    let found = in_the_way(way, None);
    assert!(found.is_empty(), "{found:?}");
    // And every unit's front stands within its own width.
    for unit in &cabin.units {
        for (name, (low, high)) in super::cabin_build::unit_fronts(unit) {
            let within = if unit.faces[0] == 0.0 {
                low.x >= unit.x0 - 1e-9 && high.x <= unit.x1 + 1e-9
            } else {
                low.z >= unit.z0 - 1e-9 && high.z <= unit.z1 + 1e-9
            };
            assert!(within, "{name} {unit:?}");
        }
    }
}

#[test]
fn every_row_of_seats_is_a_copy_of_one_detailed_model_within_its_budget() {
    let models = super::placed::parked_seats();
    // Leaning rows and the upright rows ahead of the exits' ways out.
    assert_eq!(models.len(), 2);
    let copies: usize = models.iter().map(|(_, at)| at.len()).sum();
    assert_eq!(
        copies,
        cabin().rows.len() * 2,
        "a copy each side of each row"
    );
    for (fixture, _) in &models {
        let triangles: usize = fixture.parts.iter().map(|p| p.body.indices.len() / 3).sum();
        // Three seats with headrests, trays, pockets and belts: under
        // 4,000 triangles, so 54 copies stay near 200,000 up close.
        assert!(triangles < 4_000, "{triangles}");
        // Far away, simpler copies.
        let model = fixture.model().unwrap();
        assert!(model.primitives.iter().any(|p| !p.lods.is_empty()));
    }
    let mut parts = Vec::new();
    super::cabin_build::cabin_parts(&mut parts, true);
    let triangles: usize = parts.iter().map(|p| p.body.indices.len() / 3).sum();
    assert!(triangles < 60_000, "the cabin's fittings: {triangles}");
}
