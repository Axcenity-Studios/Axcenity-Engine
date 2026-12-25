//! A metro saloon's seats: moulded shells, each holding two cushions
//! shaped on their own (a seat rolled at its front, a back fuller low
//! down), a grab rail over the shell's top and an arm rest at the aisle.
//! A pair across the car stands on a pedestal at the aisle and a bracket
//! on the wall, so nothing hangs in the air; a bench along the wall sits
//! on a plinth.

use axcenity_mesh_edit::profile::Body;
use glam::DVec3;

use super::super::seats::rounded;
use super::FLOOR;
use super::inside::{AISLE_EDGE, CEILING_MIDDLE, WALL, pole};
use crate::street_kit::{m, shapes};

/// Seat rows' pitch, the cushion's top over the floor, the back's
/// length up its lean, and its lean.
pub(super) const PITCH: f64 = 0.76;
const CUSHION: f64 = 0.45;
const BACK: f64 = 0.68;
const RECLINE: f64 = 8.0;

/// What the seats are drawn with: the cushions (in moquette), the shells,
/// the frames and pedestals under them, and the rails and poles.
#[derive(Default)]
pub(super) struct Seating {
    pub padded: Body,
    pub shells: Body,
    pub frames: Body,
    pub rails: Body,
}

impl Seating {
    /// Rows of seat pairs across the car from `a` to `b` along it: the
    /// first half facing toward `a`, the rest toward `b`, their backs
    /// together in the middle; a pole up from the aisle corner of the
    /// middle backs and of the end rows.
    pub(super) fn rows(&mut self, (a, b): (f64, f64)) {
        let count = ((b - a) / PITCH).floor() as usize;
        let count = count - count % 2;
        let middle = (a + b) / 2.0;
        for k in 0..count / 2 {
            for facing in [-1.0, 1.0] {
                let back = middle + facing * (0.03 + k as f64 * PITCH);
                for s in [-1.0, 1.0] {
                    self.pair(back, -facing, s);
                    if k == 0 && facing > 0.0 || k + 1 == count / 2 {
                        let z = s * (AISLE_EDGE + 0.03);
                        let x = back - facing * 0.02;
                        pole(
                            &mut self.rails,
                            DVec3::new(x, FLOOR + CUSHION + BACK - 0.02, z),
                            DVec3::new(x, CEILING_MIDDLE, z),
                        );
                    }
                }
            }
        }
    }

    /// A pair of seats across the car on side `s`, the foot of its back
    /// at `back`, facing `facing` (+1 toward the car's front).
    fn pair(&mut self, back: f64, facing: f64, s: f64) {
        let f = facing;
        let (sin, cos) = RECLINE.to_radians().sin_cos();
        // The back's own axes: toward whoever sits, up its lean, across.
        let forward = DVec3::new(f * cos, sin, 0.0);
        let up = DVec3::new(-f * sin, cos, 0.0);
        let flat = [DVec3::X, DVec3::Y, DVec3::Z];
        let leaning = [forward, up, DVec3::Z];
        let (z0, z1) = (s * AISLE_EDGE, s * (WALL - 0.03));
        let zc = (z0 + z1) / 2.0;
        let span = (z1 - z0).abs() / 2.0;
        let width = (2.0 * span - 0.1) / 2.0;
        let foot = DVec3::new(back, FLOOR + CUSHION, zc);
        // Two cushions, each a seat rolled at its front and a back fuller
        // low down, set in the shell between its cheeks.
        for k in [-0.5, 0.5] {
            let z = zc + k * (width + 0.03);
            rounded(
                &mut self.padded,
                DVec3::new(back + f * 0.24, FLOOR + CUSHION - 0.05, z),
                flat,
                [0.19, 0.045, width / 2.0],
                0.04,
            );
            rounded(
                &mut self.padded,
                DVec3::new(back + f * 0.41, FLOOR + CUSHION - 0.045, z),
                flat,
                [0.045, 0.055, width / 2.0],
                0.045,
            );
            rounded(
                &mut self.padded,
                foot + up * 0.17 + forward * 0.012,
                leaning,
                [0.05, 0.15, width / 2.0],
                0.045,
            );
            rounded(
                &mut self.padded,
                foot + up * 0.48,
                leaning,
                [0.035, 0.19, width / 2.0 - 0.01],
                0.035,
            );
        }
        // The shell: its back, rolled over at the top, bent round into
        // the pan under the cushions, a cheek up each side.
        let rim = span + 0.012;
        rounded(
            &mut self.shells,
            foot + up * (BACK / 2.0) - forward * 0.06,
            leaning,
            [0.018, BACK / 2.0 + 0.02, rim],
            0.016,
        );
        rounded(
            &mut self.shells,
            foot + up * (BACK + 0.01) - forward * 0.035,
            leaning,
            [0.04, 0.03, rim],
            0.028,
        );
        let bend = (RECLINE / 2.0 + 45.0).to_radians();
        let (bs, bc) = bend.sin_cos();
        rounded(
            &mut self.shells,
            foot - forward * 0.03 - DVec3::Y * 0.06,
            [
                DVec3::new(f * bc, bs, 0.0),
                DVec3::new(-f * bs, bc, 0.0),
                DVec3::Z,
            ],
            [0.06, 0.06, rim],
            0.055,
        );
        rounded(
            &mut self.shells,
            DVec3::new(back + f * 0.24, FLOOR + CUSHION - 0.115, zc),
            flat,
            [0.22, 0.025, rim],
            0.022,
        );
        for edge in [zc - rim, zc + rim] {
            rounded(
                &mut self.shells,
                foot + up * (BACK / 2.0 - 0.02) - forward * 0.025,
                leaning,
                [0.045, BACK / 2.0 + 0.01, 0.014],
                0.012,
            );
            rounded(
                &mut self.shells,
                DVec3::new(back + f * 0.23, FLOOR + CUSHION - 0.075, edge),
                flat,
                [0.22, 0.05, 0.014],
                0.012,
            );
        }
        // The arm rest at the aisle, on a post from the pan.
        let aisle = z0 - s * 0.01;
        rounded(
            &mut self.shells,
            DVec3::new(back + f * 0.26, FLOOR + CUSHION + 0.2, aisle),
            flat,
            [0.17, 0.025, 0.025],
            0.02,
        );
        rounded(
            &mut self.shells,
            DVec3::new(back + f * 0.1, FLOOR + CUSHION + 0.08, aisle),
            flat,
            [0.03, 0.12, 0.02],
            0.015,
        );
        // The grab rail over the back's top, bent down onto it at each end.
        let top = |z: f64, lift: f64| {
            (DVec3::new(back, FLOOR + CUSHION, z) + up * (BACK + lift) - forward * 0.05) / 0.35
        };
        let (za, zb) = (z0 + s * 0.04, z1 - s * 0.08);
        shapes::add(
            &mut self.rails,
            shapes::tube(
                &[top(za, 0.0), top(za, 0.07), top(zb, 0.07), top(zb, 0.0)],
                m(0.012),
                8,
            ),
        );
        // What holds it up: a pedestal near the aisle with its foot
        // plate, and a bracket from the wall under the pan.
        let x = back + f * 0.24;
        let z = z0 + s * 0.12;
        let base = FLOOR + CUSHION - 0.14;
        pole(
            &mut self.frames,
            DVec3::new(x, FLOOR, z),
            DVec3::new(x, base, z),
        );
        rounded(
            &mut self.frames,
            DVec3::new(x, FLOOR + 0.008, z),
            flat,
            [0.09, 0.008, 0.06],
            0.006,
        );
        let (wa, wb) = (s * (WALL - 0.005), s * (WALL - 0.4));
        shapes::add(
            &mut self.frames,
            shapes::mbox(
                [x - 0.05, base - 0.05, wa.min(wb)],
                [x + 0.05, base, wa.max(wb)],
                0.01,
                false,
            ),
        );
    }

    /// A bench along the wall on side `s` from `a` to `b`: seats facing
    /// across the car, their backs against the wall, one shell along it
    /// on a plinth set back under the seats.
    pub(super) fn bench(&mut self, (a, b): (f64, f64), s: f64) {
        let count = ((b - a) / 0.46).floor().max(1.0) as usize;
        let width = (b - a - 0.06) / count as f64;
        let (sin, cos) = RECLINE.to_radians().sin_cos();
        let forward = DVec3::new(0.0, sin, -s * cos);
        let up = DVec3::new(0.0, cos, s * sin);
        let flat = [DVec3::X, DVec3::Y, DVec3::Z];
        let leaning = [DVec3::X, up, forward];
        let wall = s * (WALL - 0.07);
        for k in 0..count {
            let xc = a + 0.03 + width * (k as f64 + 0.5);
            let w = width / 2.0 - 0.015;
            rounded(
                &mut self.padded,
                DVec3::new(xc, FLOOR + CUSHION - 0.05, wall - s * 0.23),
                flat,
                [w, 0.045, 0.19],
                0.04,
            );
            rounded(
                &mut self.padded,
                DVec3::new(xc, FLOOR + CUSHION - 0.045, wall - s * 0.4),
                flat,
                [w, 0.055, 0.045],
                0.045,
            );
            let foot = DVec3::new(xc, FLOOR + CUSHION, wall);
            rounded(
                &mut self.padded,
                foot + up * 0.17 + forward * 0.012,
                leaning,
                [w, 0.15, 0.05],
                0.045,
            );
            rounded(
                &mut self.padded,
                foot + up * 0.48,
                leaning,
                [w - 0.01, 0.19, 0.035],
                0.035,
            );
        }
        let foot = DVec3::new((a + b) / 2.0, FLOOR + CUSHION, wall);
        let half = (b - a) / 2.0;
        rounded(
            &mut self.shells,
            foot + up * (BACK / 2.0) - forward * 0.06,
            leaning,
            [half, BACK / 2.0 + 0.02, 0.018],
            0.016,
        );
        rounded(
            &mut self.shells,
            foot + up * (BACK + 0.01) - forward * 0.035,
            leaning,
            [half, 0.03, 0.04],
            0.028,
        );
        rounded(
            &mut self.shells,
            DVec3::new((a + b) / 2.0, FLOOR + CUSHION - 0.115, wall - s * 0.22),
            flat,
            [half, 0.025, 0.24],
            0.022,
        );
        for end in [a, b] {
            rounded(
                &mut self.shells,
                DVec3::new(end, FLOOR + CUSHION + 0.05, wall - s * 0.2),
                flat,
                [0.014, 0.17, 0.25],
                0.012,
            );
        }
        // The plinth to the floor, set back under the cushions.
        let (za, zb) = (s * (WALL - 0.01), wall - s * 0.3);
        shapes::add(
            &mut self.frames,
            shapes::mbox(
                [a + 0.05, FLOOR, za.min(zb)],
                [b - 0.05, FLOOR + CUSHION - 0.14, za.max(zb)],
                0.01,
                false,
            ),
        );
    }
}
