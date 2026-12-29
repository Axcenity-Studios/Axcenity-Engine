//! Stainless steel fittings shared by vehicles and stations: poles, rails
//! and handles as bars bent round smooth corners, and the fitting where a
//! bar meets something (a flange on a floor, ceiling or wall, a tee on
//! another bar, a socket into a seat). Every bar and joint is kept as well
//! as drawn, so a layout can be checked with [`check`]: no bar through a
//! seat or a light, none out through the room's shell, and a fitting at
//! every bar's end. The seats they serve are here too ([`seats`]), with
//! the sizes the bus and the metro share. Metres throughout; bodies are
//! drawn in units.

use axcenity_mesh_edit::profile::Body;
use glam::DVec3;

use crate::street_kit::{m, shapes};

/// A grab pole's radius (32 mm across, as measured on the photographs);
/// the thinner tube of the screen frames and handles.
pub(crate) const POLE: f64 = 0.016;
pub(crate) const TUBE: f64 = 0.012;
/// The slim tube trimming a seat's edge.
#[allow(dead_code)]
pub(crate) const TRIM: f64 = 0.009;

/// One bar: its centre line (bends already rounded), metres, and its
/// radius.
#[derive(Clone)]
pub(crate) struct Bar {
    pub points: Vec<DVec3>,
    pub radius: f64,
}

/// What a fitting joins a bar to.
#[derive(Clone, Copy, PartialEq, Debug)]
pub(crate) enum Joint {
    /// The floor, the ceiling or a wall: a flange screwed to it.
    Flange,
    /// Another bar, which runs on through it.
    Tee,
    /// A seat, the bar's end going into its frame.
    Socket,
}

#[derive(Default)]
pub(crate) struct Steel {
    pub bars: Vec<Bar>,
    /// The handles along the seats' tops: kept apart, so they can be left
    /// off.
    pub handles: Vec<Bar>,
    pub joints: Vec<(DVec3, Joint)>,
    pub fittings: Body,
}

/// `points` with each inner corner rounded over `bend` metres (less where
/// the stretches either side are short).
pub(crate) fn rounded_path(points: &[DVec3], bend: f64) -> Vec<DVec3> {
    let n = points.len();
    if n < 3 {
        return points.to_vec();
    }
    let mut out = vec![points[0]];
    for i in 1..n - 1 {
        let (a, b, c) = (points[i - 1], points[i], points[i + 1]);
        let (into, outof) = ((b - a).normalize(), (c - b).normalize());
        let turn = into.angle_between(outof);
        if turn < 1e-3 {
            out.push(b);
            continue;
        }
        let cut = (bend * (turn / 2.0).tan())
            .min(b.distance(a) * 0.45)
            .min(c.distance(b) * 0.45);
        let (p, q) = (b - into * cut, b + outof * cut);
        // A quadratic curve from p to q pulled toward the corner: round
        // enough for a bent tube.
        for k in 0..=6 {
            let t = k as f64 / 6.0;
            out.push(p * (1.0 - t) * (1.0 - t) + b * 2.0 * t * (1.0 - t) + q * t * t);
        }
    }
    out.push(points[n - 1]);
    out
}

impl Steel {
    /// A bar through `points`, its corners bent round.
    pub(crate) fn bar(&mut self, points: &[DVec3], radius: f64) {
        self.bars.push(Bar {
            points: rounded_path(points, 0.09),
            radius,
        });
    }

    /// A bar through `points` bent round its corners over `bend`, wider
    /// than a pole's usual bends.
    pub(crate) fn bent(&mut self, points: &[DVec3], radius: f64, bend: f64) {
        self.bars.push(Bar {
            points: rounded_path(points, bend),
            radius,
        });
    }

    /// A seat's top handle through `points`, bent round over `bend`.
    pub(crate) fn handle(&mut self, points: &[DVec3], bend: f64) {
        self.handles.push(Bar {
            points: rounded_path(points, bend),
            radius: TUBE,
        });
    }

    /// A flange at `at` on a surface facing `normal`, for a bar of
    /// `radius` standing off it.
    pub(crate) fn flange(&mut self, at: DVec3, normal: DVec3, radius: f64) {
        let r = |k: f64| m(radius * k);
        shapes::add(
            &mut self.fittings,
            shapes::lathe(
                at / 0.35,
                normal,
                &[
                    (0.0, r(2.4)),
                    (m(0.004), r(2.4)),
                    (m(0.008), r(2.1)),
                    (m(0.01), r(1.45)),
                    (m(0.035), r(1.3)),
                    (m(0.04), r(1.0)),
                ],
                16,
                false,
            ),
        );
        self.joints.push((at, Joint::Flange));
    }

    /// A tee where a bar of `radius` meets another running `along`
    /// through `at`: a sleeve round that bar with a boss where this one
    /// comes in.
    pub(crate) fn tee(&mut self, at: DVec3, along: DVec3, radius: f64) {
        let half = 0.045;
        shapes::add(
            &mut self.fittings,
            shapes::lathe(
                (at - along * half) / 0.35,
                along,
                &[
                    (0.0, m(radius * 1.05)),
                    (m(0.006), m(radius * 1.45)),
                    (m(2.0 * half - 0.006), m(radius * 1.45)),
                    (m(2.0 * half), m(radius * 1.05)),
                ],
                14,
                false,
            ),
        );
        self.ball(at, radius * 1.6);
        self.joints.push((at, Joint::Tee));
    }

    /// A socket where a bar of `radius` running `along` ends at `at`,
    /// going into a seat.
    pub(crate) fn socket(&mut self, at: DVec3, along: DVec3, radius: f64) {
        shapes::add(
            &mut self.fittings,
            shapes::lathe(
                (at - along * 0.04) / 0.35,
                along,
                &[
                    (0.0, m(radius * 1.05)),
                    (m(0.008), m(radius * 1.5)),
                    (m(0.04), m(radius * 1.6)),
                    (m(0.048), m(radius * 1.2)),
                ],
                12,
                false,
            ),
        );
        self.joints.push((at, Joint::Socket));
    }

    /// A ball of `radius` at `at`, as where bars cross.
    fn ball(&mut self, at: DVec3, radius: f64) {
        let rings: Vec<(f64, f64)> = (0..=8)
            .map(|k| {
                let a = std::f64::consts::PI * k as f64 / 8.0;
                (m(radius * (1.0 - a.cos())), m(radius * a.sin()))
            })
            .collect();
        shapes::add(
            &mut self.fittings,
            shapes::lathe((at - DVec3::Y * radius) / 0.35, DVec3::Y, &rings, 12, false),
        );
    }

    /// The bars and the handles drawn as tubes.
    pub(crate) fn draw(&self) -> (Body, Body) {
        let tubes = |bars: &[Bar]| {
            let mut body = Body::default();
            for bar in bars {
                let points: Vec<DVec3> = bar.points.iter().map(|p| *p / 0.35).collect();
                shapes::add(&mut body, shapes::tube(&points, m(bar.radius), 12));
            }
            body
        };
        (tubes(&self.bars), tubes(&self.handles))
    }
}

/// Seat sizes shared by the bus and the metro, metres: a row's pitch
/// (back to back), the cushion's front over the floor and its depth,
/// each place's width, and the back's top over the floor.
pub(crate) const PITCH: f64 = 0.81;
pub(crate) const SEAT_HEIGHT: f64 = 0.45;
pub(crate) const SEAT_DEPTH: f64 = 0.46;
pub(crate) const PLACE: f64 = 0.48;
pub(crate) const BACK_TOP: f64 = 1.05;
/// A 95th-percentile sitter's knee: this far ahead of the back and this
/// high over the floor, and how far clear of anything ahead it must be.
pub(crate) const KNEE: f64 = 0.66;
pub(crate) const KNEE_HEIGHT: f64 = 0.6;
#[cfg_attr(not(test), allow(dead_code))]
pub(crate) const KNEE_CLEAR: f64 = 0.05;

/// A row of seats side by side: where the middle of its back meets the
/// floor (metres), the way its sitters face (level), how many places and
/// how wide each is, and whether it's a fold-up seat folded up.
#[derive(Clone, Copy, Debug)]
pub(crate) struct SeatRow {
    pub back: DVec3,
    pub facing: DVec3,
    pub places: usize,
    pub width: f64,
    pub folded: bool,
}

/// A row of seats made: the cushions and backs' upholstery and the
/// plastic shells behind and under them (in units, like the bars), the
/// boxes they fill for [`check`] (low, high), each place's hip and knee,
/// and the back's top at each end (for a handle's or a pole's socket).
#[derive(Default)]
pub(crate) struct Seats {
    pub cushions: Body,
    pub shells: Body,
    pub solids: Vec<(DVec3, DVec3)>,
    pub hips: Vec<DVec3>,
    pub knees: Vec<DVec3>,
    pub tops: Vec<DVec3>,
}

impl SeatRow {
    /// The way along the row (to the sitters' right).
    pub(crate) fn across(&self) -> DVec3 {
        self.facing.cross(DVec3::Y).normalize()
    }
}

/// The row of seats `row`, moulded: each place its own cushion and back
/// (so the places read apart), a back leaning a little, a shell behind
/// and a pan under, the floor left open under the cushion for feet.
pub(crate) fn seats(row: &SeatRow) -> Seats {
    let (f, a, up) = (row.facing.normalize(), row.across(), DVec3::Y);
    let mut seats = Seats::default();
    let length = row.width * row.places as f64;
    let units = |p: DVec3| p / 0.35;
    // A box in metres, drawn in units, its bounds kept for the check in
    // slices along its second axis, so a leaning back's bounds hug it.
    let mut solid =
        |body: &mut Body, center: DVec3, axes: [DVec3; 3], half: [f64; 3], bevel: f64| {
            shapes::add(
                body,
                shapes::bevel_box(units(center), axes, half.map(m), m(bevel), false),
            );
            let slices = 4;
            for k in 0..slices {
                let t = (k as f64 + 0.5) / slices as f64 * 2.0 - 1.0;
                let middle = center + axes[1] * half[1] * t;
                let reach = axes[0].abs() * half[0]
                    + axes[1].abs() * (half[1] / slices as f64)
                    + axes[2].abs() * half[2];
                seats.solids.push((middle - reach, middle + reach));
            }
        };
    let lean = 0.17_f64;
    let back_up = (up * lean.cos() - f * lean.sin()).normalize();
    let back_out = a.cross(back_up).normalize();
    let back_out = if back_out.dot(f) < 0.0 {
        -back_out
    } else {
        back_out
    };
    let back_tall = BACK_TOP - SEAT_HEIGHT;
    for k in 0..row.places {
        let along = (k as f64 + 0.5) * row.width - length / 2.0;
        let at = row.back + a * along;
        let half_w = row.width / 2.0 - 0.006;
        if row.folded {
            // The cushion stood up against the back.
            solid(
                &mut seats.cushions,
                at + f * 0.085 + up * (SEAT_HEIGHT + SEAT_DEPTH / 2.0 - 0.05),
                [a, up, f],
                [half_w, SEAT_DEPTH / 2.0, 0.04],
                0.025,
            );
        } else {
            solid(
                &mut seats.cushions,
                at + f * (SEAT_DEPTH / 2.0 + 0.02) + up * (SEAT_HEIGHT - 0.04),
                [a, up, f],
                [half_w, 0.045, SEAT_DEPTH / 2.0],
                0.03,
            );
            seats.hips.push(at + f * 0.16 + up * (SEAT_HEIGHT + 0.09));
            seats.knees.push(at + f * KNEE + up * KNEE_HEIGHT);
        }
        // The back, leaning back from the cushion's rear.
        let back_middle = at + up * (SEAT_HEIGHT + 0.02) + back_up * (back_tall / 2.0);
        solid(
            &mut seats.cushions,
            back_middle + back_out * 0.01,
            [a, back_up, back_out],
            [half_w, back_tall / 2.0, 0.035],
            0.03,
        );
        solid(
            &mut seats.shells,
            back_middle - back_out * 0.035,
            [a, back_up, back_out],
            [half_w + 0.004, back_tall / 2.0 + 0.015, 0.015],
            0.012,
        );
    }
    // The pan under the cushions, and the back's top at each end.
    if !row.folded {
        solid(
            &mut seats.shells,
            row.back + f * (SEAT_DEPTH / 2.0 + 0.02) + up * (SEAT_HEIGHT - 0.1),
            [a, up, f],
            [length / 2.0, 0.015, SEAT_DEPTH / 2.0 - 0.02],
            0.01,
        );
    }
    let top = row.back + up * (SEAT_HEIGHT + 0.02) + back_up * back_tall;
    for end in [-1.0, 1.0] {
        seats.tops.push(top + a * end * (length / 2.0 - 0.04));
    }
    seats
}

/// How far over the back's top the handle runs, and how far in from the
/// row's wall end its socket stands, metres.
pub(crate) const HANDLE_LIFT: f64 = 0.09;
pub(crate) const HANDLE_IN: f64 = 0.05;

/// The handle along a row's backs (`seats`, as [`seats`] made them),
/// across the whole row: from a socket in the back's top near the wall end (`wall`, 0 or
/// 1: which of `seats.tops` is by the wall), up, along over every back,
/// and bent down into the back's top at the aisle end. Added to `steel`
/// as a handle with a socket at each end; its points are returned.
pub(crate) fn pair_handle(seats: &Seats, wall: usize, steel: &mut Steel) -> [DVec3; 4] {
    let (w, a) = (seats.tops[wall], seats.tops[1 - wall]);
    let inward = (a - w).normalize();
    let start = w + inward * HANDLE_IN;
    let up = DVec3::Y * HANDLE_LIFT;
    let points = [start, start + up, a + up - inward * 0.02, a];
    steel.handle(&points, 0.06);
    steel.socket(start, DVec3::Y, TUBE);
    steel.socket(a, DVec3::Y, TUBE);
    points
}

#[cfg(test)]
#[test]
fn a_pair_handle_runs_over_the_whole_rows_backs_and_into_them_at_both_ends() {
    let row = SeatRow {
        back: DVec3::ZERO,
        facing: DVec3::X,
        places: 2,
        width: PLACE,
        folded: false,
    };
    let seats = seats(&row);
    let mut steel = Steel::default();
    let p = pair_handle(&seats, 0, &mut steel);
    // Across nearly the whole row, over its backs' top, ends in them.
    let reach = (p[2] - p[1]).length();
    assert!(reach > row.width * 2.0 - 0.2, "{reach}");
    assert!(p[1].y > seats.tops[0].y + 0.05 && (p[3] - seats.tops[1]).length() < 1e-9);
    assert_eq!(steel.handles.len(), 1);
}

/// Whether a sitter's `knee` is [`KNEE_CLEAR`] clear of every box in
/// `solids` (low, high: metres).
#[cfg_attr(not(test), allow(dead_code))]
pub(crate) fn knee_clear(knee: DVec3, solids: &[(DVec3, DVec3)]) -> bool {
    solids
        .iter()
        .all(|&(low, high)| boxed(low, high)(knee) >= KNEE_CLEAR)
}

/// What [`check`] found wrong with a layout.
#[derive(Clone, Copy, Debug, PartialEq)]
#[cfg_attr(not(test), allow(dead_code))]
pub(crate) enum Problem {
    /// A bar runs through solid number `solid` at `at`.
    Through { at: DVec3, solid: usize },
    /// A bar leaves the room at `at` (through a floor, wall or ceiling)
    /// where no flange fixes it there.
    Outside { at: DVec3 },
    /// A bar ends at `at` with no fitting there.
    LooseEnd { at: DVec3 },
}

/// How near a fitting a point must be to count as held by it, metres.
#[cfg_attr(not(test), allow(dead_code))]
const HELD: f64 = 0.06;

/// Every problem with `steel`'s bars and handles, walked in 1 cm steps:
/// each `solids` entry gives how far a point is outside a solid (below
/// zero inside it; see [`boxed`]), and a bar of radius `r` must stay `r`
/// clear of each but where a socket takes it into one; `inside(p, r)`
/// says whether a bar of radius `r` at `p` is within the room, which it
/// must be but where a flange fixes it to the shell. Both ends of every
/// bar need a fitting.
#[cfg_attr(not(test), allow(dead_code))]
pub(crate) fn check(
    steel: &Steel,
    solids: &[&dyn Fn(DVec3) -> f64],
    inside: &dyn Fn(DVec3, f64) -> bool,
) -> Vec<Problem> {
    let near = |p: DVec3, kind: Option<Joint>| {
        steel
            .joints
            .iter()
            .any(|(j, k)| kind.is_none_or(|kind| kind == *k) && j.distance(p) < HELD)
    };
    let mut problems = Vec::new();
    for bar in steel.bars.iter().chain(&steel.handles) {
        let r = bar.radius;
        for end in [bar.points.first(), bar.points.last()]
            .into_iter()
            .flatten()
        {
            if !near(*end, None) {
                problems.push(Problem::LooseEnd { at: *end });
            }
        }
        for w in bar.points.windows(2) {
            let steps = (w[0].distance(w[1]) / 0.01).ceil().max(1.0) as usize;
            for k in 0..=steps {
                let p = w[0].lerp(w[1], k as f64 / steps as f64);
                if !near(p, Some(Joint::Socket)) {
                    for (solid, gap) in solids.iter().enumerate() {
                        if gap(p) <= r - 0.002 {
                            problems.push(Problem::Through { at: p, solid });
                        }
                    }
                }
                if !near(p, Some(Joint::Flange)) && !inside(p, r) {
                    problems.push(Problem::Outside { at: p });
                }
            }
        }
    }
    problems
}

/// How far a point is outside the box from `low` to `high` (metres;
/// below zero inside it), for [`check`].
#[cfg_attr(not(test), allow(dead_code))]
pub(crate) fn boxed(low: DVec3, high: DVec3) -> impl Fn(DVec3) -> f64 {
    move |p: DVec3| {
        let out = (low - p).max(p - high);
        let outside = out.max(DVec3::ZERO).length();
        outside + out.max_element().min(0.0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_bent_bar_keeps_its_ends_and_rounds_its_corner() {
        let path = rounded_path(
            &[
                DVec3::ZERO,
                DVec3::new(0.0, 1.0, 0.0),
                DVec3::new(1.0, 1.0, 0.0),
            ],
            0.1,
        );
        assert_eq!(path[0], DVec3::ZERO);
        assert_eq!(*path.last().unwrap(), DVec3::new(1.0, 1.0, 0.0));
        // The corner itself is cut: nothing reaches it.
        assert!(
            path.iter()
                .all(|p| p.distance(DVec3::new(0.0, 1.0, 0.0)) > 0.02)
        );
    }

    /// A room 2 m square and high, its floor at 0.
    fn room(p: DVec3, r: f64) -> bool {
        p.y - r >= -1e-6 && p.y + r <= 2.0 + 1e-6 && p.x.abs() + r <= 1.0 && p.z.abs() + r <= 1.0
    }

    #[test]
    fn a_pole_from_floor_to_ceiling_flanged_at_both_ends_is_sound() {
        let mut steel = Steel::default();
        let (foot, top) = (DVec3::ZERO, DVec3::new(0.0, 2.0, 0.0));
        steel.bar(&[foot, top], POLE);
        steel.flange(foot, DVec3::Y, POLE);
        steel.flange(top, -DVec3::Y, POLE);
        assert_eq!(check(&steel, &[], &room), vec![]);
        // Drawn: the pole a tube, its two flanges fittings.
        let (bars, handles) = steel.draw();
        assert!(!bars.positions.is_empty() && handles.positions.is_empty());
        assert!(!steel.fittings.positions.is_empty());
    }

    #[test]
    fn a_bar_through_a_seat_or_with_a_loose_end_is_found() {
        let seat = boxed(DVec3::new(-0.3, 0.4, -0.3), DVec3::new(0.3, 0.5, 0.3));
        let mut steel = Steel::default();
        let (foot, top) = (DVec3::ZERO, DVec3::new(0.0, 1.5, 0.0));
        steel.bar(&[foot, top], POLE);
        steel.flange(foot, DVec3::Y, POLE);
        let problems = check(&steel, &[&seat], &room);
        assert!(problems.contains(&Problem::LooseEnd { at: top }));
        assert!(
            problems.iter().any(
                |p| matches!(p, Problem::Through { solid: 0, at } if (at.y - 0.45).abs() < 0.06)
            )
        );
        // Ending in a socket in the seat's top instead is sound.
        let mut steel = Steel::default();
        let into = DVec3::new(0.0, 0.5, 0.0);
        steel.bar(&[into, DVec3::new(0.0, 0.5, 0.0) + DVec3::Y * 0.8], TUBE);
        steel.socket(into, -DVec3::Y, TUBE);
        steel.tee(DVec3::new(0.0, 1.3, 0.0), DVec3::X, TUBE);
        assert_eq!(check(&steel, &[&seat], &room), vec![]);
    }

    #[test]
    fn a_row_of_seats_has_a_hip_and_a_knee_per_place_and_its_sitters_knees_clear_it() {
        let row = SeatRow {
            back: DVec3::ZERO,
            facing: -DVec3::Z,
            places: 2,
            width: PLACE,
            folded: false,
        };
        let seats = seats(&row);
        assert_eq!(
            (seats.hips.len(), seats.knees.len(), seats.tops.len()),
            (2, 2, 2)
        );
        for knee in &seats.knees {
            assert!(knee.z < -0.6 && knee_clear(*knee, &seats.solids));
        }
        // A row a pitch ahead leaves this row's knees clear; one closer
        // doesn't.
        let ahead = |gap: f64| seats_ahead(&row, gap);
        assert!(seats.knees.iter().all(|k| knee_clear(*k, &ahead(PITCH))));
        assert!(!seats.knees.iter().all(|k| knee_clear(*k, &ahead(0.6))));
        // Folded up, it seats no one.
        let folded = super::seats(&SeatRow {
            folded: true,
            ..row
        });
        assert!(folded.hips.is_empty() && !folded.solids.is_empty());
    }

    fn seats_ahead(row: &SeatRow, gap: f64) -> Vec<(DVec3, DVec3)> {
        super::seats(&SeatRow {
            back: row.back + row.facing * gap,
            ..*row
        })
        .solids
    }

    #[test]
    fn a_bar_out_through_the_wall_is_found_but_not_where_a_flange_fixes_it() {
        let mut steel = Steel::default();
        let (a, b) = (DVec3::new(0.0, 1.0, 0.0), DVec3::new(1.2, 1.0, 0.0));
        steel.bar(&[a, b], POLE);
        steel.flange(a, DVec3::X, POLE);
        steel.flange(b, -DVec3::X, POLE);
        assert!(
            check(&steel, &[], &room)
                .iter()
                .any(|p| matches!(p, Problem::Outside { at } if at.x > 1.05))
        );
        let mut steel = Steel::default();
        let b = DVec3::new(1.0, 1.0, 0.0);
        steel.bar(&[a, b], POLE);
        steel.flange(a, DVec3::X, POLE);
        steel.flange(b, -DVec3::X, POLE);
        assert_eq!(check(&steel, &[], &room), vec![]);
    }
}
