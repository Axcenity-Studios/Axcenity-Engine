//! The airliner's cabin, laid out: where each row of seats, galley,
//! lavatory and overhead bin goes, and the space kept clear by each door
//! and overwing exit. Metres, in the airliner's own space (its nose
//! along -Z). What's drawn from it is in `cabin_build.rs`.
//!
//! One class, six across (three either side of one aisle), at a 0.81 m
//! (32 in) pitch: as roomy as the metro car's seats, so a 95th-percentile
//! sitter's knee clears the seat ahead (`fittings::KNEE`). A galley and a
//! lavatory stand between the cockpit and the front doors, two
//! lavatories just ahead of the back doors and a galley across the back
//! behind them. The rows round the overwing exits leave a way out to
//! each exit, and the rows just ahead of those ways don't lean back.

use super::airliner::{BODY_Y, NOSE};
use super::airliner_skin::{DOOR_LONG, DOOR_SILL, DOORS, exit_middles};

/// The cabin floor's height: level with the doors' sills.
pub(super) const FLOOR: f64 = BODY_Y + DOOR_SILL;
/// How far the cabin's walls and ceiling lie inside the skin (its frames
/// and insulation).
pub(super) const LINING: f64 = 0.12;
/// The cockpit's wall and the wall at the cabin's back.
pub(super) const FRONT_WALL: f64 = NOSE + 3.9;
pub(super) const BACK_WALL: f64 = NOSE + 31.5;

/// Half the aisle's width between the armrests (0.52 m: more than the
/// 15 in, 0.38 m, low down and 20 in, 0.51 m, higher up that an aisle
/// for twenty seats or more needs).
pub(super) const AISLE: f64 = 0.26;
/// Each seat's width between its armrests' middles, and an armrest's.
pub(super) const SEAT_WIDE: f64 = 0.46;
pub(super) const ARM: f64 = 0.05;
/// From one row to the next (32 in).
pub(super) const PITCH: f64 = 0.81;
/// The seat cushion's top over the floor, and how deep it is from the
/// backrest's front to its front edge.
pub(super) const PAN_HIGH: f64 = 0.45;
pub(super) const PAN_DEEP: f64 = 0.46;
/// The backrest: how thick, how far over the cushion it reaches, how
/// much of it stands upright before it leans, and how far it leans.
pub(super) const BACK_THICK: f64 = 0.08;
pub(super) const BACK_HIGH: f64 = 0.7;
pub(super) const BACK_UPRIGHT: f64 = 0.25;
pub(super) const RECLINE_DEGREES: f64 = 12.0;
/// The armrests' tops over the floor.
pub(super) const ARM_HIGH: f64 = 0.64;

/// Half of each overwing exit's way out between the rows (0.4 m wide,
/// more than the 13 in, 0.33 m, an exit's passage needs).
pub(super) const PASSAGE: f64 = 0.2;
/// The space kept clear either side of each door along the body.
pub(super) const DOOR_CLEAR: f64 = 0.1;
/// How deep the lavatories and galleys are, how high they stand, and
/// how far the front two leave between them for the way to the cockpit.
pub(super) const LAVATORY_DEEP: f64 = 0.9;
pub(super) const UNIT_HIGH: f64 = 2.05;
pub(super) const COCKPIT_WAY: f64 = 0.38;
/// How far the back lavatories reach in from the walls.
pub(super) const BACK_LAVATORY_IN: f64 = 0.45;
/// A galley's worktop over the floor.
pub(super) const WORKTOP: f64 = 0.98;

/// The overhead bins: how far in from the middle their fronts are, the
/// heights of their fronts' bottom and top over the floor, and how long
/// each one is at most.
pub(super) const BIN_IN: f64 = 0.66;
pub(super) const BIN_LOW: f64 = 1.62;
pub(super) const BIN_TOP: f64 = 2.04;
pub(super) const BIN_LONG: f64 = 1.62;
/// A bin's door: the radius its lip is rounded by at the bottom, and
/// how far its top is set back towards the wall from its lip, as it
/// curves up and back to the ceiling.
pub(super) const BIN_ROUND: f64 = 0.06;
pub(super) const BIN_BACK: f64 = 0.16;
/// How far a bin's underside falls from its lip to where it meets the
/// wall, and how far out from the lip it falls over (it curves up from
/// the wall, flattening towards the lip over the aisle seat).
pub(super) const BIN_DROP: f64 = 0.1;
const BIN_SPAN: f64 = 1.0;

/// The height of a bin's underside `x` across from the middle (either
/// side): level with its lip's bottom, falling the further out.
pub(super) fn bin_under(x: f64) -> f64 {
    let t = ((x.abs() - BIN_IN - BIN_ROUND) / BIN_SPAN).clamp(0.0, 1.0);
    FLOOR + BIN_LOW - BIN_DROP * t * t
}
/// The ceiling over the aisle: its middle's height over the floor.
pub(super) const CEILING: f64 = 2.16;

/// One row of six seats.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Row {
    /// Where its backrests' backs are, at the cushion (Z).
    pub back: f64,
    /// Whether it's beside an overwing exit (its seats face the way out).
    pub exit: bool,
    /// Whether its backrests stand upright (a row just ahead of an
    /// exit's way out doesn't lean into it).
    pub upright: bool,
}

impl Row {
    /// Where the backrests' fronts are, where a sitter's back rests (Z).
    pub fn hip(&self) -> f64 {
        self.back - BACK_THICK
    }

    /// Where the cushions' front edges are (Z).
    pub fn front(&self) -> f64 {
        self.hip() - PAN_DEEP
    }
}

/// The middles across (X) of the three seats on the right of the aisle,
/// aisle seat first; those on the left are mirrored.
pub(super) fn seat_middles() -> [f64; 3] {
    [0, 1, 2].map(|i| AISLE + ARM / 2.0 + SEAT_WIDE / 2.0 + i as f64 * SEAT_WIDE)
}

/// The armrests' middles across (X) on the right, aisle side first.
pub(super) fn arm_middles() -> [f64; 4] {
    [0, 1, 2, 3].map(|i| AISLE + ARM / 2.0 + i as f64 * SEAT_WIDE)
}

/// What a unit standing on the floor is.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Kind {
    Galley,
    Lavatory,
}

/// A galley or lavatory: from `x0` to `x1` across (where either reaches
/// the wall it follows the wall's curve), `z0` to `z1` along, its door
/// or front on the side `faces` (a unit vector, X or Z).
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Unit {
    pub kind: Kind,
    pub x0: f64,
    pub x1: f64,
    pub z0: f64,
    pub z1: f64,
    pub faces: [f64; 2],
}

/// The cabin's layout.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct Cabin {
    /// Front to back.
    pub rows: Vec<Row>,
    pub units: Vec<Unit>,
    /// Where the bins run along the body (Z, from, to).
    pub bins: (f64, f64),
    /// Each door's clear space along the body (Z, from, to), front then
    /// back.
    pub doors: [(f64, f64); 2],
    /// Each overwing exit's way out along the body (Z, from, to).
    pub exits: [(f64, f64); 2],
}

/// How far out from the middle the cabin's wall is at `z`, `y` high: the
/// skin's section brought in by [`LINING`] (0 above or below it).
pub(super) fn wall_at(z: f64, y: f64) -> f64 {
    super::airliner_door::reach(z, y, LINING)
}

/// The nearest the wall comes to the middle over `z0` to `z1`, `y` high.
pub(super) fn wall_within(z0: f64, z1: f64, y: f64) -> f64 {
    (0..=16)
        .map(|k| wall_at(z0 + (z1 - z0) * k as f64 / 16.0, y))
        .fold(f64::INFINITY, f64::min)
}

/// The cabin's layout.
pub(super) fn cabin() -> Cabin {
    let door = |d: f64| (NOSE + d - DOOR_CLEAR, NOSE + d + DOOR_LONG + DOOR_CLEAR);
    let doors = [door(DOORS[0]), door(DOORS[1])];
    let exits = exit_middles().map(|e| (e - PASSAGE, e + PASSAGE));
    // A row's back for its cushion's front edge at `front`.
    let back_for = |front: f64| front + PAN_DEEP + BACK_THICK;
    // From the front doors' space back to the first exit's way out, as
    // many rows as fit; the last ends where that way begins.
    let mut rows = Vec::new();
    let ahead = exits[0].0;
    let ahead_count = ((ahead - back_for(doors[0].1)) / PITCH).floor() as usize;
    for k in (0..=ahead_count).rev() {
        rows.push(Row {
            back: ahead - k as f64 * PITCH,
            exit: false,
            upright: k == 0,
        });
    }
    // A row between the two ways out, and one behind the second.
    rows.push(Row {
        back: back_for(exits[0].1),
        exit: true,
        upright: true,
    });
    rows.push(Row {
        back: back_for(exits[1].1),
        exit: true,
        upright: false,
    });
    // Then rows back to the lavatories ahead of the back doors.
    let lavatories = doors[1].0 - LAVATORY_DEEP;
    loop {
        let back = rows.last().map_or(0.0, |r: &Row| r.back) + PITCH;
        if back > lavatories - 0.04 {
            break;
        }
        rows.push(Row {
            back,
            exit: false,
            upright: false,
        });
    }
    // The front units' faces stop short of the doors' space, so what's
    // on them (doors, carts) stands clear of it.
    let front = doors[0].0 - 0.05;
    let wide = 3.0;
    let units = vec![
        // A lavatory on the left and a galley on the right between the
        // cockpit and the front doors, the way to the cockpit between
        // them; the lavatory's door and the galley face back into the
        // doors' space.
        Unit {
            kind: Kind::Lavatory,
            x0: -wide,
            x1: -COCKPIT_WAY,
            z0: FRONT_WALL,
            z1: front,
            faces: [0.0, 1.0],
        },
        Unit {
            kind: Kind::Galley,
            x0: COCKPIT_WAY,
            x1: wide,
            z0: FRONT_WALL,
            z1: front,
            faces: [0.0, 1.0],
        },
        // A lavatory either side ahead of the back doors, their doors
        // onto the aisle.
        Unit {
            kind: Kind::Lavatory,
            x0: -wide,
            x1: -BACK_LAVATORY_IN,
            z0: lavatories,
            z1: doors[1].0,
            faces: [1.0, 0.0],
        },
        Unit {
            kind: Kind::Lavatory,
            x0: BACK_LAVATORY_IN,
            x1: wide,
            z0: lavatories,
            z1: doors[1].0,
            faces: [-1.0, 0.0],
        },
        // The galley across the back, facing forward into the back
        // doors' space.
        Unit {
            kind: Kind::Galley,
            x0: -wide,
            x1: wide,
            z0: doors[1].1 + 0.05,
            z1: BACK_WALL,
            faces: [0.0, -1.0],
        },
    ];
    let bins = (
        rows.first().map_or(0.0, |r| r.front()) - 0.05,
        rows.last().map_or(0.0, |r| r.back) + 0.02,
    );
    Cabin {
        rows,
        units,
        bins,
        doors,
        exits,
    }
}

/// A box (low, high corners) round a solid thing in the cabin, for the
/// layout's checks.
pub(super) type Solid = (glam::DVec3, glam::DVec3);

/// The unit's section across, its corners round (X, Y), following the
/// wall where it reaches it.
pub(super) fn unit_section(unit: &Unit) -> Vec<(f64, f64)> {
    let heights: Vec<f64> = (0..=10)
        .map(|k| FLOOR + UNIT_HIGH * k as f64 / 10.0)
        .collect();
    let wall = |y: f64| wall_within(unit.z0, unit.z1, y) - 0.005;
    let mut section = Vec::new();
    // Up the right side, back down the left.
    for &y in &heights {
        section.push((unit.x1.min(wall(y)), y));
    }
    for &y in heights.iter().rev() {
        section.push((unit.x0.max(-wall(y)), y));
    }
    section.dedup_by(|a, b| (a.0 - b.0).abs() < 1e-9 && (a.1 - b.1).abs() < 1e-9);
    section
}
