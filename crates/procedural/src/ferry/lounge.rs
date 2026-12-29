//! The car ferry's passenger lounge, inside: a room with a band of
//! windows all round and a doorway in each end onto the open deck; down
//! each window side bays of facing seats, some with a table between them;
//! rows of seats back to back across the middle, a handle over each row's
//! backs; a wheelchair space beside the windows near each doorway, with a
//! wall rail; and a clear way from each doorway to it. The seats and the
//! handles are the ones the metro and the bus share (`fittings`), and the
//! layout is checked as theirs is: every sitter's knee clear of the seat
//! ahead, every handle in a fitting, a wheelchair's room kept clear.

use axcenity_mesh_edit::profile::Body;
use glam::DVec3;

use crate::fittings::{self, PLACE, SeatRow, Seats, Steel};
use crate::street_kit::shapes;

/// The walls' thickness, the window band (from how high to how high over
/// the floor), the room's height, and each end's doorway: its width.
const WALL: f64 = 0.15;
pub(super) const BAND: (f64, f64) = (0.9, 2.1);
pub(super) const TWEEN: f64 = 2.6;
const DOORWAY: f64 = 1.1;
/// The aisle down the middle, end doorway to end doorway, and the way in
/// from each end across the room.
const AISLE: f64 = 1.4;
const CROSS: f64 = 1.5;
/// Facing seats by the windows: their backs this far apart, two places
/// a row; a table between the pair in every other bay.
const FACING: f64 = 1.95;
const BAY_GAP: f64 = 0.1;
const TABLE: (f64, f64, f64) = (0.5, 0.7, 0.75);
/// Rows across the middle: places a row, how far apart the blocks are
/// across, and where the first row's back stands from the middle.
const ROW_PLACES: usize = 3;
const BLOCK_GAP: f64 = 0.96;
const BACK_TO_BACK: f64 = 0.22;
/// A wheelchair's space (as the metro's: 1.22 by 0.76 m), how wide a way
/// it needs to roll there, and its wall rail's height.
pub(super) const CHAIR: (f64, f64) = (1.22, 0.76);
#[cfg_attr(not(test), allow(dead_code))]
pub(super) const CHAIR_WAY: f64 = 0.81;
const CHAIR_RAIL: f64 = 0.85;

/// What the lounge's inside is made of.
#[derive(Default)]
pub(super) struct Lounge {
    pub walls: Body,
    pub glass: Body,
    pub frames: Body,
    pub floor: Body,
    pub ceiling: Body,
    pub lights: Body,
    pub cushions: Body,
    pub shells: Body,
    pub tables: Body,
    pub steel: Body,
    pub handles: Body,
    pub chair_mats: Body,
    /// For the checks: every seat row made, the tables' boxes, the
    /// wheelchair spaces (low, high corners, metres) and the room's inside
    /// (x, z half sizes).
    pub rows: Vec<Seats>,
    pub table_boxes: Vec<(DVec3, DVec3)>,
    pub chairs: Vec<(DVec3, DVec3)>,
    pub inside: (f64, f64),
    pub fitted: Steel,
}

fn block(body: &mut Body, a: [f64; 3], b: [f64; 3]) {
    let lo = [a[0].min(b[0]), a[1].min(b[1]), a[2].min(b[2])];
    let hi = [a[0].max(b[0]), a[1].max(b[1]), a[2].max(b[2])];
    shapes::add(body, shapes::mbox(lo, hi, 0.0, false));
}

/// The lounge on a floor `floor` over the keel, `lx` either side of the
/// middle along the ship and `lz` across, its outside faces there.
pub(super) fn lounge(floor: f64, lx: f64, lz: f64) -> Lounge {
    let mut made = Lounge::default();
    let (ix, iz) = (lx - WALL, lz - WALL);
    made.inside = (ix, iz);
    shell(&mut made, floor, lx, lz);
    // Down each window side, from the far end, bays of facing seats; a
    // wheelchair space by the windows at the near end, by the doorway.
    // The room is the same turned end for end, as the ship is.
    for s in [-1.0, 1.0] {
        // The near end on this side.
        let near = s;
        let wall_z = s * iz;
        let chair_x = (near * (ix - 0.05), near * (ix - 0.05 - CHAIR.0));
        let chair_z = (wall_z, wall_z - s * CHAIR.1);
        let low = DVec3::new(chair_x.0.min(chair_x.1), floor, chair_z.0.min(chair_z.1));
        let high = DVec3::new(
            chair_x.0.max(chair_x.1),
            floor + 1.4,
            chair_z.0.max(chair_z.1),
        );
        made.chairs.push((low, high));
        block(
            &mut made.chair_mats,
            [low.x, floor + 0.02, low.z],
            [high.x, floor + 0.026, high.z],
        );
        // Its rail along the wall beside it, bent back to the wall at
        // each end, flanged there.
        let rail_z = wall_z - s * 0.07;
        let (r0, r1) = (low.x + 0.1, high.x - 0.1);
        let at = |x: f64, z: f64| DVec3::new(x, floor + CHAIR_RAIL, z);
        made.fitted.bent(
            &[
                at(r0, wall_z),
                at(r0, rail_z),
                at(r1, rail_z),
                at(r1, wall_z),
            ],
            fittings::POLE,
            0.04,
        );
        for x in [r0, r1] {
            made.fitted
                .flange(at(x, wall_z), DVec3::Z * -s, fittings::POLE);
        }
        // The bays from the far end toward the space, as many as fit
        // short of the way across in front of it.
        let row_wide = PLACE * 2.0;
        let stop = ix - CROSS;
        let mut k = 0;
        loop {
            let a = -near * ix + near * (k as f64 * (FACING + BAY_GAP));
            let b = a + near * FACING;
            if near * b > stop {
                break;
            }
            let z = wall_z - s * (row_wide / 2.0 + 0.04);
            for (back, facing) in [(a, near), (b, -near)] {
                row(
                    &mut made,
                    SeatRow {
                        back: DVec3::new(back + facing * 0.05, floor, z),
                        facing: DVec3::X * facing,
                        places: 2,
                        width: PLACE,
                        folded: false,
                    },
                    true,
                );
            }
            if k % 2 == 0 {
                let mid = (a + b) / 2.0;
                table(
                    &mut made,
                    floor,
                    DVec3::new(mid, floor, wall_z - s * (TABLE.1 / 2.0 + 0.02)),
                );
            }
            k += 1;
        }
    }
    // A luggage rack against each end wall, on the half without the
    // wheelchair space.
    for end in [-1.0, 1.0] {
        rack(&mut made, floor, end, ix);
    }
    // Rows across the middle, two blocks a side of the aisle, back to back
    // at the middle, facing each end.
    let row_wide = PLACE * ROW_PLACES as f64;
    let window_rows = iz - PLACE * 2.0 - 0.04;
    for s in [-1.0, 1.0] {
        for block_k in 0..2 {
            let z0 = AISLE / 2.0 + block_k as f64 * (row_wide + BLOCK_GAP);
            let z = s * (z0 + row_wide / 2.0);
            if z0 + row_wide > window_rows - BLOCK_GAP + 1e-9 {
                continue;
            }
            for out in [-1.0, 1.0] {
                let mut k = 0;
                loop {
                    let back = out * (BACK_TO_BACK + k as f64 * fittings::PITCH);
                    // Its sitters' knees short of the way across.
                    if back.abs() + fittings::KNEE + fittings::KNEE_CLEAR > ix - CROSS {
                        break;
                    }
                    row(
                        &mut made,
                        SeatRow {
                            back: DVec3::new(back, floor, z),
                            facing: DVec3::X * out,
                            places: ROW_PLACES,
                            width: PLACE,
                            folded: false,
                        },
                        false,
                    );
                    k += 1;
                }
            }
        }
    }
    let (steel, handles) = made.fitted.draw();
    shapes::add(&mut made.steel, steel);
    shapes::add(&mut made.steel, std::mem::take(&mut made.fitted.fittings));
    made.handles = handles;
    made
}

/// One row of seats, made and kept; with a handle over its backs unless
/// it stands by the window (`by_window`, held by the table or the wall).
fn row(made: &mut Lounge, row: SeatRow, by_window: bool) {
    let seats = fittings::seats(&row);
    shapes::add(&mut made.cushions, seats.cushions.clone());
    shapes::add(&mut made.shells, seats.shells.clone());
    if !by_window {
        // Its socket near the end away from the middle aisle.
        let wall = usize::from(seats.tops[1].z.abs() > seats.tops[0].z.abs());
        fittings::pair_handle(&seats, wall, &mut made.fitted);
    }
    made.rows.push(Seats {
        solids: seats.solids,
        hips: seats.hips,
        knees: seats.knees,
        tops: seats.tops,
        ..Seats::default()
    });
}

/// How deep a luggage rack is from the wall, how long along it, where
/// it starts from the middle aisle, its shelves' heights and its height.
const RACK: (f64, f64, f64) = (0.45, 2.4, 1.0);
const SHELVES: [f64; 2] = [0.35, 0.95];
const RACK_TALL: f64 = 1.5;

/// A luggage rack against the end wall at `end` (-1 or 1), on the side
/// away from that end's wheelchair space: four uprights flanged to the
/// floor, rails tee'd to them at each shelf, a deck on each between.
fn rack(made: &mut Lounge, floor: f64, end: f64, ix: f64) {
    let (deep, long, from) = RACK;
    let r = fittings::POLE;
    let xs = [end * (ix - 0.05), end * (ix - 0.05 - deep)];
    // The wheelchair space at this end is on the side +Z·end.
    let zs = [-end * from, -end * (from + long)];
    for &x in &xs {
        for &z in &zs {
            let foot = DVec3::new(x, floor, z);
            made.fitted.bar(&[foot, foot + DVec3::Y * RACK_TALL], r);
            made.fitted.flange(foot, DVec3::Y, r);
            made.fitted.flange(foot + DVec3::Y * RACK_TALL, DVec3::Y, r);
        }
    }
    for &h in &SHELVES {
        let y = floor + h;
        for &x in &xs {
            let (a, b) = (DVec3::new(x, y, zs[0]), DVec3::new(x, y, zs[1]));
            made.fitted.bar(&[a, b], fittings::TUBE);
            made.fitted.tee(a, DVec3::Y, r);
            made.fitted.tee(b, DVec3::Y, r);
        }
        // The deck between the rails, kept off the uprights.
        let inset = r + 0.01;
        let low = DVec3::new(
            xs[0].min(xs[1]) + inset,
            y - fittings::TUBE - 0.03,
            zs[0].min(zs[1]) + inset,
        );
        let high = DVec3::new(
            xs[0].max(xs[1]) - inset,
            y - fittings::TUBE - 0.005,
            zs[0].max(zs[1]) - inset,
        );
        block(&mut made.tables, low.to_array(), high.to_array());
        made.table_boxes.push((low, high));
    }
}

/// A table between a pair of facing seats, its top's middle over `at`:
/// a top on a post and a bracket to the wall.
fn table(made: &mut Lounge, floor: f64, at: DVec3) {
    let (long, wide, high) = TABLE;
    let low = DVec3::new(at.x - long / 2.0, floor + high - 0.03, at.z - wide / 2.0);
    let top = DVec3::new(at.x + long / 2.0, floor + high, at.z + wide / 2.0);
    block(&mut made.tables, low.to_array(), top.to_array());
    made.table_boxes.push((low, top));
    let post = DVec3::new(at.x, floor, at.z + at.z.signum() * (wide / 2.0 - 0.12));
    made.fitted
        .bar(&[post, post + DVec3::Y * (high - 0.03)], fittings::POLE);
    made.fitted.flange(post, DVec3::Y, fittings::POLE);
    made.fitted
        .socket(post + DVec3::Y * (high - 0.03), DVec3::Y, fittings::POLE);
}

/// The room's walls (a band of windows all round, a doorway in each
/// end), floor, ceiling and its lights.
fn shell(made: &mut Lounge, floor: f64, lx: f64, lz: f64) {
    let (y0, y1, y2) = (floor + BAND.0, floor + BAND.1, floor + TWEEN);
    for s in [-1.0, 1.0] {
        // The sides: under and over the band, the glass in it, posts.
        let (za, zb) = (s * lz, s * (lz - WALL));
        block(&mut made.walls, [-lx, floor, za], [lx, y0, zb]);
        block(&mut made.walls, [-lx, y1, za], [lx, y2, zb]);
        let zg = s * (lz - WALL / 2.0);
        block(
            &mut made.glass,
            [-lx + WALL, y0, zg - 0.01],
            [lx - WALL, y1, zg + 0.01],
        );
        let panes = 9;
        for k in 0..=panes {
            let x = -lx + WALL + (2.0 * (lx - WALL)) * k as f64 / panes as f64;
            block(&mut made.frames, [x - 0.05, y0, za], [x + 0.05, y1, zb]);
        }
        // The ends: the same, but a doorway in the middle through the
        // wall under the band, its glass round it.
        let (xa, xb) = (s * lx, s * (lx - WALL));
        let d = DOORWAY / 2.0;
        for (z0, z1) in [(-lz, -d), (d, lz)] {
            block(&mut made.walls, [xa, floor, z0], [xb, y0, z1]);
            let xg = s * (lx - WALL / 2.0);
            let (g0, g1) = if z0 < 0.0 {
                (-lz + WALL, -d - 0.05)
            } else {
                (d + 0.05, lz - WALL)
            };
            block(&mut made.glass, [xg - 0.01, y0, g0], [xg + 0.01, y1, g1]);
            let panes = 4;
            for k in 0..=panes {
                let z = g0 + (g1 - g0) * k as f64 / panes as f64;
                block(&mut made.frames, [xa, y0, z - 0.05], [xb, y1, z + 0.05]);
            }
        }
        block(&mut made.walls, [xa, y1, -lz], [xb, y2, lz]);
        // The doorway's frame.
        for z in [-d, d] {
            block(&mut made.frames, [xa, floor, z - 0.06], [xb, y1, z + 0.06]);
        }
    }
    let (ix, iz) = (lx - WALL, lz - WALL);
    block(&mut made.floor, [-ix, floor, -iz], [ix, floor + 0.02, iz]);
    block(&mut made.ceiling, [-ix, y2 - 0.05, -iz], [ix, y2, iz]);
    // Light panels in rows over the seats.
    let mut x = -ix + 0.9;
    while x < ix - 0.6 {
        for z in [-iz + 0.8, -2.2, 2.2, iz - 0.8] {
            block(
                &mut made.lights,
                [x - 0.5, y2 - 0.07, z - 0.15],
                [x + 0.5, y2 - 0.05, z + 0.15],
            );
        }
        x += 2.0;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fittings::{Problem, boxed, check, knee_clear};

    fn made() -> Lounge {
        lounge(9.6, 6.5, 6.65)
    }

    /// Every seat's and table's box.
    fn solids(made: &Lounge) -> Vec<(DVec3, DVec3)> {
        made.rows
            .iter()
            .flat_map(|r| r.solids.iter().copied())
            .chain(made.table_boxes.iter().copied())
            .collect()
    }

    #[test]
    fn every_sitter_has_room_for_their_knees_and_most_rows_a_handle() {
        let made = made();
        let solids = solids(&made);
        let places: usize = made.rows.iter().map(|r| r.knees.len()).sum();
        assert!(places > 100, "{places} places");
        for row in &made.rows {
            for &knee in &row.knees {
                assert!(knee_clear(knee, &solids), "knee at {knee} hits something");
            }
        }
        assert!(made.fitted.handles.len() * 2 > made.rows.len(), "handles");
        assert!(made.table_boxes.len() >= 4, "tables in some bays");
    }

    #[test]
    fn no_handle_or_rail_runs_through_a_seat_or_out_of_the_room_or_hangs_loose() {
        let made = made();
        let boxes: Vec<_> = solids(&made)
            .into_iter()
            .map(|(lo, hi)| boxed(lo, hi))
            .collect();
        let solid_refs: Vec<&dyn Fn(DVec3) -> f64> =
            boxes.iter().map(|b| b as &dyn Fn(DVec3) -> f64).collect();
        let (ix, iz) = made.inside;
        let inside = |p: DVec3, r: f64| p.x.abs() + r <= ix + 1e-6 && p.z.abs() + r <= iz + 1e-6;
        let problems: Vec<Problem> = check(&made.fitted, &solid_refs, &inside);
        assert!(problems.is_empty(), "{problems:?}");
    }

    #[test]
    fn a_wheelchair_has_its_space_by_the_windows_and_a_clear_way_from_each_doorway() {
        let made = made();
        let solids = solids(&made);
        assert_eq!(made.chairs.len(), 2);
        let (ix, _) = made.inside;
        for &(low, high) in &made.chairs {
            let size = high - low;
            assert!(size.x >= CHAIR.0 - 1e-9 && size.z >= CHAIR.1 - 1e-9);
            // Nothing in it.
            let clear = |lo: DVec3, hi: DVec3| {
                solids
                    .iter()
                    .all(|&(a, b)| a.x >= hi.x || b.x <= lo.x || a.z >= hi.z || b.z <= lo.z)
            };
            assert!(clear(low, high), "the space at {low} is taken");
            // From the doorway in its end along the end wall to it, a way
            // `CHAIR_WAY` wide.
            let end = low.x.signum();
            let way_x = (end * (ix - CHAIR_WAY), end * ix);
            let (wx0, wx1) = (way_x.0.min(way_x.1), way_x.0.max(way_x.1));
            let (wz0, wz1) = (low.z.min(0.0), high.z.max(0.0));
            assert!(
                clear(DVec3::new(wx0, 0.0, wz0), DVec3::new(wx1, 0.0, wz1)),
                "no clear way to {low}"
            );
        }
    }
}
