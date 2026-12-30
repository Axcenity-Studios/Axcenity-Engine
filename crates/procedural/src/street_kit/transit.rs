//! A bus stop at its real size: a three-bay glass and steel shelter with
//! a bench inside and a lit map case at one end, the stop's sign on its
//! pole with a timetable case, a solar-powered arrival sign, and the
//! concrete pad they stand on. In the kit's own space (Y up, the street
//! toward -Z, origin at the middle of the foot on the ground).
//!
//! And the round litter bin beside it. Free-standing benches are the
//! sidewalk kit's (`streetscape`).

use axcenity_core::{Color3, Material};
use axcenity_mesh_edit::profile::Body;
use glam::DVec3;

use super::shapes::{self, bar, bevel_box, lathe, mbox};
use super::stencil::{letters, text_length};
use super::{Fixture, Part, m, put};

/// Powder-coated steel, the dark grey most shelters are.
const FRAME: Color3 = Color3::new(0.2, 0.21, 0.22);
/// Tempered glass, faintly green at its edges.
const GLASS: Color3 = Color3::new(0.78, 0.88, 0.88);
/// A bench's perforated stainless seat, brushed.
const SEAT: Color3 = Color3::new(0.62, 0.63, 0.64);
/// Galvanized poles and brackets.
const GALVANIZED: Color3 = Color3::new(0.6, 0.62, 0.62);
/// Transit blue and the white on it.
const TRANSIT_BLUE: Color3 = Color3::new(0.06, 0.24, 0.6);
const SIGN_WHITE: Color3 = Color3::new(0.92, 0.93, 0.93);
/// A lit poster's paper, a route map's land and water, and its print.
const POSTER: Color3 = Color3::new(0.78, 0.8, 0.82);
const MAP_LAND: Color3 = Color3::new(0.74, 0.76, 0.62);
const MAP_WATER: Color3 = Color3::new(0.45, 0.62, 0.78);
const PRINT: Color3 = Color3::new(0.18, 0.2, 0.24);
/// An arrival sign's black screen and its amber lights.
const SCREEN: Color3 = Color3::new(0.02, 0.02, 0.02);
const AMBER: Color3 = Color3::new(1.0, 0.58, 0.1);
/// Solar cells and the aluminium round them.
const CELLS: Color3 = Color3::new(0.05, 0.08, 0.2);
const ALUMINIUM: Color3 = Color3::new(0.7, 0.71, 0.72);
/// A litter bin's dark powder coat and its black liner.
const BIN: Color3 = Color3::new(0.16, 0.17, 0.18);
const LINER: Color3 = Color3::new(0.03, 0.03, 0.03);
/// Broom-finished concrete and its saw-cut joints.
const PAD_CONCRETE: Color3 = Color3::new(0.66, 0.65, 0.62);
const JOINT: Color3 = Color3::new(0.3, 0.3, 0.29);

/// The shelter: three 1.5 m bays, 1.5 m deep, its eaves 2.3 m up.
const BAY: f64 = 1.5;
const BAYS: usize = 3;
const DEPTH: f64 = 1.5;
const EAVE: f64 = 2.3;
/// How far the roof arches above its eaves, and overhangs front, back
/// and ends.
const RISE: f64 = 0.16;
const OVER_FRONT: f64 = 0.2;
const OVER_BACK: f64 = 0.08;
const OVER_END: f64 = 0.1;
/// Posts: 75 mm square tube.
const POST: f64 = 0.075;
/// Wall glass from just off the ground to just under the eaves.
const GLASS_LOW: f64 = 0.15;
const GLASS_HIGH: f64 = 2.12;

/// The roof's top over `z` (metres), arched front to back.
fn roof_at(z: f64) -> f64 {
    let (front, back) = (-DEPTH / 2.0 - OVER_FRONT, DEPTH / 2.0 + OVER_BACK);
    let mid = (front + back) / 2.0;
    let half = (back - front) / 2.0;
    let t = (z - mid) / half;
    EAVE + RISE * (1.0 - t * t)
}

/// A square post from the ground to `top` at (`x`, `z`), on its base
/// plate with four anchor bolts.
fn post(x: f64, z: f64, top: f64, frames: &mut Body, bolts: &mut Body) {
    let h = POST / 2.0;
    shapes::add(
        frames,
        mbox([x - h, 0.0, z - h], [x + h, top, z + h], 0.004, true),
    );
    shapes::add(
        frames,
        mbox(
            [x - 0.1, 0.0, z - 0.1],
            [x + 0.1, 0.012, z + 0.1],
            0.002,
            false,
        ),
    );
    for (sx, sz) in [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)] {
        let at = DVec3::new(x + sx * 0.075, 0.012, z + sz * 0.075) / 0.35;
        shapes::add(
            bolts,
            lathe(
                at,
                DVec3::Y,
                &[(0.0, m(0.012)), (m(0.025), m(0.009))],
                6,
                false,
            ),
        );
    }
}

/// A glass pane between two corners (metres) in its frame's rails: the
/// pane, a rail along its foot and its head.
fn pane(a: [f64; 3], b: [f64; 3], glass: &mut Body, frames: &mut Body) {
    shapes::add(glass, mbox(a, b, 0.0, true));
    let (lo, hi) = (
        DVec3::from(a).min(DVec3::from(b)),
        DVec3::from(a).max(DVec3::from(b)),
    );
    let thick = (hi - lo).min_element();
    let grow = DVec3::new(
        if hi.x - lo.x == thick { 0.012 } else { 0.0 },
        0.0,
        if hi.z - lo.z == thick { 0.012 } else { 0.0 },
    );
    for y in [lo.y, hi.y] {
        shapes::add(
            frames,
            mbox(
                (DVec3::new(lo.x, y - 0.025, lo.z) - grow).into(),
                (DVec3::new(hi.x, y + 0.025, hi.z) + grow).into(),
                0.003,
                false,
            ),
        );
    }
}

/// The lit map case at the shelter's -X end, its two faces outward and
/// in: a steel cabinet with a glowing poster each side, `band` on its
/// head, a route map and a timetable printed on it.
fn map_case(x: f64, band: &str, parts: &mut Vec<Part>) {
    let (w, low, high, thick) = (1.25, 0.12, 2.08, 0.14);
    let z0 = DEPTH / 2.0 - POST / 2.0 - w;
    let z1 = DEPTH / 2.0 - POST / 2.0;
    put(
        parts,
        Part::new(
            "ShelterFrames",
            mbox(
                [x - thick / 2.0, low, z0],
                [x + thick / 2.0, high, z1],
                0.01,
                true,
            ),
            Material::Plastic,
            FRAME,
        )
        .colliding(),
    );
    let border = 0.06;
    let (pz0, pz1, py0, py1) = (z0 + border, z1 - border, low + border, high - border);
    let mut lit = Body::default();
    let mut map_land = Body::default();
    let mut map_water = Body::default();
    let mut print = Body::default();
    let mut header = Body::default();
    let mut names = Body::default();
    for side in [-1.0, 1.0] {
        let face = x + side * (thick / 2.0 + 0.001);
        let layer = |n: f64| face + side * 0.001 * n;
        shapes::add(
            &mut lit,
            mbox(
                [x + side * thick / 2.0, py0, pz0],
                [face, py1, pz1],
                0.0,
                false,
            ),
        );
        // A transit-blue band across the head with what stops here.
        shapes::add(
            &mut header,
            mbox([face, py1 - 0.22, pz0], [layer(1.0), py1, pz1], 0.0, false),
        );
        // The route map: land, a river through it, the routes in print.
        let (my0, my1) = (py0 + 0.75, py1 - 0.3);
        let (mz0, mz1) = (pz0 + 0.06, pz1 - 0.06);
        shapes::add(
            &mut map_land,
            mbox([face, my0, mz0], [layer(1.0), my1, mz1], 0.0, false),
        );
        let river = |t: f64| {
            DVec3::new(
                layer(2.0),
                my0 + (my1 - my0) * t,
                mz0 + (mz1 - mz0) * (0.6 + 0.18 * (t * 5.0).sin()),
            ) / 0.35
        };
        for k in 0..8 {
            let (a, b) = (river(k as f64 / 8.0), river((k + 1) as f64 / 8.0));
            shapes::add(&mut map_water, bar(a, b, m(0.06), m(0.001), DVec3::X, 0.0));
        }
        let route = [
            (0.1, 0.15),
            (0.35, 0.3),
            (0.45, 0.62),
            (0.7, 0.7),
            (0.9, 0.88),
        ];
        for pair in route.windows(2) {
            let at = |(u, v): (f64, f64)| {
                DVec3::new(layer(3.0), my0 + (my1 - my0) * v, mz0 + (mz1 - mz0) * u) / 0.35
            };
            shapes::add(
                &mut print,
                bar(at(pair[0]), at(pair[1]), m(0.018), m(0.001), DVec3::X, 0.0),
            );
        }
        // The timetable under it: rows of print.
        for row in 0..9 {
            let y = py0 + 0.08 + row as f64 * 0.065;
            for (u0, u1) in [(0.06, 0.42), (0.52, 0.94 - 0.04 * (row % 3) as f64)] {
                shapes::add(
                    &mut print,
                    mbox(
                        [face, y, pz0 + (pz1 - pz0) * u0],
                        [layer(1.0), y + 0.022, pz0 + (pz1 - pz0) * u1],
                        0.0,
                        false,
                    ),
                );
            }
        }
        // The name on the band, reading left to right from outside.
        let height = 0.12;
        let length = text_length(band) * height;
        let right = DVec3::Z * -side;
        let start = (pz0 + pz1) / 2.0 + side * length / 2.0;
        shapes::add(
            &mut names,
            letters(
                band,
                m(height),
                DVec3::new(layer(1.0), py1 - 0.17, start) / 0.35,
                right,
                DVec3::Y,
                m(0.001),
            ),
        );
    }
    put(
        parts,
        Part::new("ShelterPosters", lit, Material::Neon, POSTER),
    );
    put(
        parts,
        Part::new(
            "ShelterMapLand",
            map_land,
            Material::SmoothPlastic,
            MAP_LAND,
        ),
    );
    put(
        parts,
        Part::new(
            "ShelterMapWater",
            map_water,
            Material::SmoothPlastic,
            MAP_WATER,
        ),
    );
    put(
        parts,
        Part::new(
            "ShelterPosterBands",
            header,
            Material::SmoothPlastic,
            TRANSIT_BLUE,
        ),
    );
    put(
        parts,
        Part::new(
            "ShelterPosterNames",
            names,
            Material::SmoothPlastic,
            SIGN_WHITE,
        ),
    );
    put(
        parts,
        Part::new("ShelterPrint", print, Material::SmoothPlastic, PRINT),
    );
}

/// A backless bench of perforated stainless slats on two pedestals, its
/// seat 0.45 m up, split into three seats by armrests.
fn bench(z_back: f64, parts: &mut Vec<Part>) {
    let (length, deep, seat) = (1.8, 0.42, 0.45);
    let (z0, z1) = (z_back - deep, z_back);
    let mut slats = Body::default();
    let mut legs = Body::default();
    let count = 6;
    let pitch = deep / count as f64;
    for k in 0..count {
        let z = z0 + pitch * (k as f64 + 0.5);
        shapes::add(
            &mut slats,
            mbox(
                [-length / 2.0, seat - 0.03, z - pitch * 0.38],
                [length / 2.0, seat, z + pitch * 0.38],
                0.004,
                false,
            ),
        );
    }
    // One box round the seat for bumping into and sitting on.
    shapes::add(
        &mut legs,
        mbox(
            [-length / 2.0 + 0.02, seat - 0.07, z0 + 0.03],
            [length / 2.0 - 0.02, seat - 0.03, z1 - 0.03],
            0.004,
            true,
        ),
    );
    for x in [-0.65, 0.65] {
        // A flat pedestal plate on a foot, bolted down.
        shapes::add(
            &mut legs,
            mbox(
                [x - 0.02, 0.0, z0 + 0.06],
                [x + 0.02, seat - 0.07, z1 - 0.06],
                0.004,
                true,
            ),
        );
        shapes::add(
            &mut legs,
            mbox(
                [x - 0.07, 0.0, z0 + 0.02],
                [x + 0.07, 0.015, z1 - 0.02],
                0.003,
                false,
            ),
        );
    }
    for x in [-0.9, -0.3, 0.3, 0.9] {
        // An armrest: a bent flat bar from the seat's back, over, down
        // to its front.
        let at = |y: f64, z: f64| DVec3::new(x, y, z) / 0.35;
        let corners = [
            at(seat, z1 - 0.04),
            at(seat + 0.2, z1 - 0.06),
            at(seat + 0.2, z0 + 0.1),
            at(seat, z0 + 0.04),
        ];
        for pair in corners.windows(2) {
            shapes::add(
                &mut legs,
                bar(pair[0], pair[1], m(0.012), m(0.045), DVec3::X, m(0.003)),
            );
        }
    }
    put(
        parts,
        Part::new("ShelterBench", slats, Material::Plastic, SEAT),
    );
    put(
        parts,
        Part::new("ShelterBenchFrame", legs, Material::Plastic, FRAME).colliding(),
    );
}

/// A three-bay bus shelter, 4.5 m long and 1.5 m deep, open to the
/// street: steel posts on base plates, glass at the back and the +X end,
/// a lit map case at the -X end, an arched glass roof on four ribs, and
/// a bench inside.
pub fn bus_shelter() -> Fixture {
    shelter("BUS STOP")
}

/// The same shelter on a station's platform, its posters headed TRAINS.
pub fn platform_shelter() -> Fixture {
    shelter("TRAINS")
}

/// A shelter whose map case's posters are headed `band`.
fn shelter(band: &str) -> Fixture {
    let mut parts = Vec::new();
    let mut frames = Body::default();
    let mut bolts = Body::default();
    let mut glass = Body::default();
    let length = BAY * BAYS as f64;
    let (front, back) = (-DEPTH / 2.0, DEPTH / 2.0);
    let xs: Vec<f64> = (0..=BAYS).map(|k| -length / 2.0 + BAY * k as f64).collect();
    let rib = 0.09;
    // Back posts at every rib; front posts at the ends only.
    for &x in &xs {
        post(x, back, roof_at(back) - rib, &mut frames, &mut bolts);
    }
    for x in [xs[0], xs[BAYS]] {
        post(x, front, roof_at(front) - rib, &mut frames, &mut bolts);
    }
    // Eave beams along the front and back, under the ribs.
    for z in [front, back] {
        let top = roof_at(z) - rib;
        shapes::add(
            &mut frames,
            mbox(
                [-length / 2.0 - POST / 2.0, top - 0.12, z - 0.04],
                [length / 2.0 + POST / 2.0, top, z + 0.04],
                0.005,
                true,
            ),
        );
    }
    // Back glass in each bay, the +X end glazed.
    let h = POST / 2.0;
    for pair in xs.windows(2) {
        pane(
            [pair[0] + h + 0.01, GLASS_LOW, back - 0.006],
            [pair[1] - h - 0.01, GLASS_HIGH, back + 0.006],
            &mut glass,
            &mut frames,
        );
    }
    let end = length / 2.0;
    pane(
        [end - 0.006, GLASS_LOW, front + h + 0.01],
        [end + 0.006, GLASS_HIGH, back - h - 0.01],
        &mut glass,
        &mut frames,
    );
    // The roof: a rib over each post line, arched, with glass between and
    // a fascia along the front and back edges.
    let (z0, z1) = (front - OVER_FRONT, back + OVER_BACK);
    let steps = 10;
    let arc = |x: f64, k: usize, lift: f64| {
        let z = z0 + (z1 - z0) * k as f64 / steps as f64;
        DVec3::new(x, roof_at(z) + lift, z) / 0.35
    };
    for &x in &xs {
        let x = x.clamp(-end - OVER_END + 0.03, end + OVER_END - 0.03);
        for k in 0..steps {
            shapes::add(
                &mut frames,
                bar(
                    arc(x, k, -rib / 2.0),
                    arc(x, k + 1, -rib / 2.0),
                    m(0.06),
                    m(rib),
                    DVec3::Y,
                    m(0.004),
                ),
            );
        }
    }
    let roof_glass = 0.012;
    for k in 0..steps {
        shapes::add(
            &mut glass,
            bar(
                arc(0.0, k, -roof_glass / 2.0 - 0.005),
                arc(0.0, k + 1, -roof_glass / 2.0 - 0.005),
                m(length + 2.0 * OVER_END),
                m(roof_glass),
                DVec3::Y,
                0.0,
            ),
        );
    }
    for z in [z0, z1] {
        let y = roof_at(z);
        shapes::add(
            &mut frames,
            mbox(
                [-end - OVER_END, y - 0.11, z - 0.025],
                [end + OVER_END, y + 0.005, z + 0.025],
                0.005,
                false,
            ),
        );
    }
    // The roof's ends: a rim over each end rib's outside.
    for x in [-end - OVER_END, end + OVER_END] {
        for k in 0..steps {
            let a = DVec3::new(x / 0.35, arc(x, k, 0.0).y, arc(x, k, 0.0).z);
            let b = DVec3::new(x / 0.35, arc(x, k + 1, 0.0).y, arc(x, k + 1, 0.0).z);
            shapes::add(
                &mut frames,
                bar(
                    a - DVec3::Y * m(0.05),
                    b - DVec3::Y * m(0.05),
                    m(0.03),
                    m(0.11),
                    DVec3::Y,
                    m(0.003),
                ),
            );
        }
    }
    // One thin box under the roof glass for what lands on it: only its
    // convex piece, drawn as nothing (the glass shows).
    glass.pieces.extend(
        bevel_box(
            DVec3::new(0.0, roof_at(0.0) - 0.04, (z0 + z1) / 2.0) / 0.35,
            [DVec3::X, DVec3::Y, DVec3::Z],
            [m(end + OVER_END), m(0.04), m((z1 - z0) / 2.0)],
            m(0.004),
            true,
        )
        .pieces,
    );
    put(
        &mut parts,
        Part::new("ShelterFrames", frames, Material::Plastic, FRAME).colliding(),
    );
    put(
        &mut parts,
        Part::new("ShelterBolts", bolts, Material::Metal, GALVANIZED),
    );
    put(
        &mut parts,
        Part::new("ShelterGlass", glass, Material::Glass, GLASS).colliding(),
    );
    map_case(-end, band, &mut parts);
    bench(back - 0.06, &mut parts);
    Fixture {
        parts,
        points: Vec::new(),
        lights: Vec::new(),
    }
}

/// Lettering and pictures on a sign face looking along `toward` (-1 for
/// -Z, 1 for +Z) at `z`: what's drawn, `right` the way its text reads.
struct Face {
    z: f64,
    toward: f64,
}

impl Face {
    /// The face `n` thin layers out from the plate.
    fn at(&self, n: f64) -> f64 {
        self.z + self.toward * 0.0012 * n
    }
    fn right(&self) -> DVec3 {
        DVec3::X * self.toward
    }
    /// A flat box on the face, `x0..x1` by `y0..y1` (metres), layer `n`.
    fn patch(&self, x0: f64, x1: f64, y0: f64, y1: f64, n: f64) -> Body {
        mbox([x0, y0, self.at(n - 1.0)], [x1, y1, self.at(n)], 0.0, false)
    }
    /// `text` `height` tall, centred on `x`, its foot at `y`, layer `n`.
    fn text(&self, text: &str, height: f64, x: f64, y: f64, n: f64) -> Body {
        let length = text_length(text) * height;
        let start = x - self.right().x * length / 2.0;
        letters(
            text,
            m(height),
            DVec3::new(start, y, self.at(n - 1.0)) / 0.35,
            self.right(),
            DVec3::Y,
            m(0.0012),
        )
    }
}

/// A bus pictogram `w` wide centred on (`x`, `y`) on `face`: a body with
/// rounded corners, its windscreen and windows, and two wheels.
fn bus_pictogram(face: &Face, x: f64, y: f64, w: f64, body: &mut Body, windows: &mut Body) {
    let h = w * 0.62;
    let (x0, x1, y0, y1) = (
        x - w / 2.0,
        x + w / 2.0,
        y - h / 2.0 + w * 0.08,
        y + h / 2.0,
    );
    shapes::add(body, face.patch(x0, x1, y0 + w * 0.04, y1 - w * 0.04, 3.0));
    shapes::add(body, face.patch(x0 + w * 0.04, x1 - w * 0.04, y0, y1, 3.0));
    // Windows across the top, a door below the first.
    let panes = 4;
    let gap = w * 0.05;
    let pane = (w - gap * (panes + 1) as f64) / panes as f64;
    for k in 0..panes {
        let px = x0 + gap + k as f64 * (pane + gap);
        shapes::add(
            windows,
            face.patch(px, px + pane, y1 - w * 0.3, y1 - w * 0.08, 4.0),
        );
    }
    shapes::add(
        windows,
        face.patch(
            x0 + gap,
            x0 + gap + pane * 0.7,
            y0 + w * 0.08,
            y1 - w * 0.34,
            4.0,
        ),
    );
    // Two wheels below the body.
    for wx in [x0 + w * 0.24, x1 - w * 0.24] {
        shapes::add(
            body,
            lathe(
                DVec3::new(wx, y0, face.at(2.0)) / 0.35,
                DVec3::Z * face.toward,
                &[(0.0, m(w * 0.11)), (0.0012 / 0.35 * 1.0, m(w * 0.11))],
                12,
                false,
            ),
        );
    }
}

/// A bus stop sign on its pole: a 0.45 by 0.6 m transit-blue flag at the
/// top with the bus and BUS STOP on both faces, a timetable case lower
/// down facing the street, the pole set 0.6 m in the ground.
pub fn bus_stop_sign() -> Fixture {
    let mut parts = Vec::new();
    let radius = 0.03;
    let top = 3.0;
    let mut pole = Body::default();
    shapes::add(
        &mut pole,
        lathe(
            DVec3::new(0.0, -0.6, 0.0) / 0.35,
            DVec3::Y,
            &[
                (0.0, m(radius)),
                (m(top + 0.6), m(radius)),
                (m(top + 0.6), m(radius * 1.2)),
                (m(top + 0.63), m(radius * 1.2)),
                (m(top + 0.65), m(radius * 0.6)),
            ],
            12,
            true,
        ),
    );
    // The flag beside the pole, on two clamp brackets.
    let (w, h) = (0.45, 0.6);
    let (fx0, fx1) = (radius + 0.03, radius + 0.03 + w);
    let (fy0, fy1) = (top - 0.05 - h, top - 0.05);
    let mut blue = Body::default();
    shapes::add(
        &mut blue,
        mbox([fx0, fy0, -0.0015], [fx1, fy1, 0.0015], 0.002, false),
    );
    for y in [fy0 + 0.08, fy1 - 0.08] {
        shapes::add(
            &mut pole,
            lathe(
                DVec3::new(0.0, y - 0.02, 0.0) / 0.35,
                DVec3::Y,
                &[(0.0, m(radius + 0.006)), (m(0.04), m(radius + 0.006))],
                12,
                false,
            ),
        );
        shapes::add(
            &mut pole,
            mbox(
                [radius, y - 0.02, -0.006],
                [fx0 + 0.03, y + 0.02, 0.006],
                0.002,
                false,
            ),
        );
    }
    let mut white = Body::default();
    let mut pictogram = Body::default();
    let mut windows = Body::default();
    let fx = (fx0 + fx1) / 2.0;
    for toward in [-1.0, 1.0] {
        let face = Face {
            z: 0.0015 * toward,
            toward,
        };
        // A white field with the bus in blue, the words under it in white.
        shapes::add(
            &mut white,
            face.patch(fx0 + 0.03, fx1 - 0.03, fy1 - 0.31, fy1 - 0.03, 1.0),
        );
        bus_pictogram(&face, fx, fy1 - 0.17, 0.25, &mut pictogram, &mut windows);
        shapes::add(&mut white, face.text("BUS", 0.085, fx, fy0 + 0.16, 1.0));
        shapes::add(&mut white, face.text("STOP", 0.085, fx, fy0 + 0.04, 1.0));
    }
    // The timetable case on the pole's street side.
    let face = Face {
        z: -radius - 0.05,
        toward: -1.0,
    };
    let (cw, cy0, cy1) = (0.26, 1.25, 1.67);
    shapes::add(
        &mut blue,
        mbox(
            [-cw / 2.0, cy0, -radius - 0.05],
            [cw / 2.0, cy1, -radius],
            0.006,
            false,
        ),
    );
    shapes::add(
        &mut white,
        face.patch(
            -cw / 2.0 + 0.02,
            cw / 2.0 - 0.02,
            cy0 + 0.02,
            cy1 - 0.06,
            1.0,
        ),
    );
    let mut print = Body::default();
    for row in 0..10 {
        let y = cy0 + 0.04 + row as f64 * 0.03;
        shapes::add(
            &mut print,
            face.patch(
                -cw / 2.0 + 0.035,
                cw / 2.0 - 0.035 - 0.03 * (row % 2) as f64,
                y,
                y + 0.012,
                2.0,
            ),
        );
    }
    for y in [cy0 + 0.06, cy1 - 0.1] {
        shapes::add(
            &mut pole,
            lathe(
                DVec3::new(0.0, y, 0.0) / 0.35,
                DVec3::Y,
                &[(0.0, m(radius + 0.006)), (m(0.03), m(radius + 0.006))],
                12,
                false,
            ),
        );
    }
    put(
        &mut parts,
        Part::new("BusStopPoles", pole, Material::Plastic, GALVANIZED).colliding(),
    );
    put(
        &mut parts,
        Part::new("BusStopSigns", blue, Material::SmoothPlastic, TRANSIT_BLUE),
    );
    put(
        &mut parts,
        Part::new(
            "BusStopSignWhite",
            white,
            Material::SmoothPlastic,
            SIGN_WHITE,
        ),
    );
    put(
        &mut parts,
        Part::new(
            "BusStopPictograms",
            pictogram,
            Material::SmoothPlastic,
            TRANSIT_BLUE,
        ),
    );
    put(
        &mut parts,
        Part::new(
            "BusStopPictogramWindows",
            windows,
            Material::SmoothPlastic,
            SIGN_WHITE,
        ),
    );
    put(
        &mut parts,
        Part::new("BusStopPrint", print, Material::SmoothPlastic, PRINT),
    );
    Fixture {
        parts,
        points: Vec::new(),
        lights: Vec::new(),
    }
}

/// A solar-powered real-time arrival sign: a 3.4 m pole on a concrete
/// collar, an amber LED screen 0.95 m wide facing the street with the
/// next buses on it, and a solar panel tilted at its top.
pub fn arrival_sign() -> Fixture {
    let mut parts = Vec::new();
    let radius = 0.045;
    let top = 3.4;
    let mut pole = Body::default();
    shapes::add(
        &mut pole,
        lathe(
            DVec3::ZERO,
            DVec3::Y,
            &[
                (0.0, m(radius)),
                (m(top), m(radius)),
                (m(top + 0.02), m(radius * 0.7)),
            ],
            12,
            true,
        ),
    );
    let mut collar = Body::default();
    shapes::add(
        &mut collar,
        lathe(
            DVec3::new(0.0, -0.5, 0.0) / 0.35,
            DVec3::Y,
            &[(0.0, m(0.2)), (m(0.58), m(0.2)), (m(0.6), m(0.18))],
            16,
            true,
        ),
    );
    // The screen's housing in front of the pole, on two straps.
    let (w, h, d) = (0.95, 0.34, 0.14);
    let (y0, y1) = (2.3, 2.3 + h);
    let (z0, z1) = (-radius - 0.02 - d, -radius - 0.02);
    let mut housing = Body::default();
    shapes::add(
        &mut housing,
        mbox([-w / 2.0, y0, z0], [w / 2.0, y1, z1], 0.012, true),
    );
    // A hood over the screen against the sun.
    shapes::add(
        &mut housing,
        mbox(
            [-w / 2.0, y1 - 0.015, z0 - 0.06],
            [w / 2.0, y1, z0],
            0.004,
            false,
        ),
    );
    for y in [y0 + 0.06, y1 - 0.06] {
        shapes::add(
            &mut housing,
            mbox(
                [-0.05, y - 0.02, z1],
                [0.05, y + 0.02, radius + 0.01],
                0.003,
                false,
            ),
        );
    }
    let face = Face {
        z: z0,
        toward: -1.0,
    };
    let mut screen = Body::default();
    shapes::add(
        &mut screen,
        face.patch(-w / 2.0 + 0.04, w / 2.0 - 0.04, y0 + 0.04, y1 - 0.04, 1.0),
    );
    // Two lines: the route's way and its next bus, minutes as a bar of
    // lights at the right. Seen from the street, +X is its left.
    let mut lights = Body::default();
    let line = 0.085;
    let left = w / 2.0 - 0.08;
    for (k, text) in ["NORTH", "TO PARK"].iter().enumerate() {
        let y = y1 - 0.06 - line - k as f64 * (line + 0.045);
        let length = text_length(text) * line;
        shapes::add(
            &mut lights,
            face.text(text, line, left - length / 2.0, y, 2.0),
        );
        let dots = 2 + 3 * k;
        for dot in 0..dots {
            let x = -w / 2.0 + 0.09 + dot as f64 * 0.03;
            shapes::add(
                &mut lights,
                face.patch(x - 0.01, x + 0.01, y, y + line, 2.0),
            );
        }
    }
    // The solar panel on a bracket above, tilted 35 degrees to the sun.
    let tilt = 35f64.to_radians();
    let up = DVec3::new(0.0, tilt.sin(), tilt.cos());
    let normal = DVec3::new(0.0, tilt.cos(), -tilt.sin());
    let centre = DVec3::new(0.0, top + 0.25, 0.0);
    let (pw, ph) = (0.66, 0.54);
    let mut frame = Body::default();
    shapes::add(
        &mut frame,
        bevel_box(
            centre / 0.35,
            [DVec3::X, up, normal],
            [m(pw / 2.0), m(ph / 2.0), m(0.02)],
            m(0.004),
            false,
        ),
    );
    shapes::add(
        &mut frame,
        bar(
            DVec3::new(0.0, top - 0.05, 0.0) / 0.35,
            (centre - normal * 0.02) / 0.35,
            m(0.05),
            m(0.05),
            DVec3::Z,
            m(0.003),
        ),
    );
    let mut cells = Body::default();
    let rows = 4;
    let columns = 6;
    for r in 0..rows {
        for c in 0..columns {
            let u = -pw / 2.0 + 0.03 + (pw - 0.06) * (c as f64 + 0.5) / columns as f64;
            let v = -ph / 2.0 + 0.03 + (ph - 0.06) * (r as f64 + 0.5) / rows as f64;
            let at = centre + DVec3::X * u + up * v + normal * 0.0205;
            shapes::add(
                &mut cells,
                bevel_box(
                    at / 0.35,
                    [DVec3::X, up, normal],
                    [
                        m((pw - 0.06) / columns as f64 / 2.0 - 0.004),
                        m((ph - 0.06) / rows as f64 / 2.0 - 0.004),
                        m(0.001),
                    ],
                    0.0,
                    false,
                ),
            );
        }
    }
    put(
        &mut parts,
        Part::new("ArrivalSignPoles", pole, Material::Plastic, GALVANIZED).colliding(),
    );
    put(
        &mut parts,
        Part::new(
            "ArrivalSignCollars",
            collar,
            Material::Concrete,
            PAD_CONCRETE,
        )
        .colliding(),
    );
    put(
        &mut parts,
        Part::new("ArrivalSignHousings", housing, Material::Plastic, FRAME).colliding(),
    );
    put(
        &mut parts,
        Part::new(
            "ArrivalSignScreens",
            screen,
            Material::SmoothPlastic,
            SCREEN,
        ),
    );
    put(
        &mut parts,
        Part::new("ArrivalSignLights", lights, Material::Neon, AMBER),
    );
    put(
        &mut parts,
        Part::new("SolarPanelFrames", frame, Material::Plastic, ALUMINIUM),
    );
    put(
        &mut parts,
        Part::new("SolarCells", cells, Material::SmoothPlastic, CELLS),
    );
    Fixture {
        parts,
        points: Vec::new(),
        lights: Vec::new(),
    }
}

/// The concrete pad a stop stands on: 6 by 3 m, 150 mm thick, its top
/// 20 mm proud of the ground, saw-cut into 1.5 m squares.
pub fn bus_stop_pad() -> Fixture {
    let (w, d, rise) = (6.0, 3.0, 0.02);
    let mut parts = Vec::new();
    put(
        &mut parts,
        Part::new(
            "BusStopPads",
            mbox(
                [-w / 2.0, rise - 0.15, -d / 2.0],
                [w / 2.0, rise, d / 2.0],
                0.006,
                true,
            ),
            Material::Concrete,
            PAD_CONCRETE,
        )
        .colliding(),
    );
    let mut joints = Body::default();
    let cut = 0.008;
    let mut x = -w / 2.0 + 1.5;
    while x < w / 2.0 - 0.1 {
        shapes::add(
            &mut joints,
            mbox(
                [x - cut, rise, -d / 2.0 + 0.01],
                [x + cut, rise + 0.001, d / 2.0 - 0.01],
                0.0,
                false,
            ),
        );
        x += 1.5;
    }
    shapes::add(
        &mut joints,
        mbox(
            [-w / 2.0 + 0.01, rise, -cut],
            [w / 2.0 - 0.01, rise + 0.001, cut],
            0.0,
            false,
        ),
    );
    put(
        &mut parts,
        Part::new("BusStopPadJoints", joints, Material::Concrete, JOINT),
    );
    Fixture {
        parts,
        points: Vec::new(),
        lights: Vec::new(),
    }
}

/// A round litter bin, 0.6 m across and 0.95 m tall: a dark steel shell
/// of upright slats round its black liner, banded top and foot, and a
/// lid with an opening in its middle, bolted to the ground.
pub fn litter_bin() -> Fixture {
    let mut parts = Vec::new();
    let (r, tall) = (0.3, 0.95);
    let mut shell = Body::default();
    // The bands at the foot and the top, and the lid sloping in to the
    // opening's rim.
    shapes::add(
        &mut shell,
        lathe(
            DVec3::ZERO,
            DVec3::Y,
            &[(0.0, m(r)), (m(0.08), m(r)), (m(0.08), m(r - 0.01))],
            32,
            true,
        ),
    );
    shapes::add(
        &mut shell,
        lathe(
            DVec3::new(0.0, tall - 0.1, 0.0) / 0.35,
            DVec3::Y,
            &[
                (0.0, m(r - 0.01)),
                (0.0, m(r + 0.005)),
                (m(0.07), m(r + 0.005)),
                (m(0.1), m(r - 0.06)),
                (m(0.1), m(0.17)),
                (m(0.085), m(0.16)),
            ],
            32,
            false,
        ),
    );
    let slats = 28;
    for k in 0..slats {
        let a = std::f64::consts::TAU * k as f64 / slats as f64;
        let out = DVec3::new(a.cos(), 0.0, a.sin());
        let foot = out * (r - 0.006) + DVec3::Y * 0.08;
        let head = out * (r - 0.006) + DVec3::Y * (tall - 0.1);
        shapes::add(
            &mut shell,
            bar(foot / 0.35, head / 0.35, m(0.035), m(0.006), out, m(0.002)),
        );
    }
    // Something to bump into round the whole.
    shell.pieces.extend(
        lathe(
            DVec3::ZERO,
            DVec3::Y,
            &[(0.0, m(r)), (m(tall), m(r))],
            12,
            true,
        )
        .pieces,
    );
    let mut liner = Body::default();
    shapes::add(
        &mut liner,
        lathe(
            DVec3::new(0.0, 0.08, 0.0) / 0.35,
            DVec3::Y,
            &[(0.0, m(r - 0.03)), (m(tall - 0.19), m(r - 0.03))],
            24,
            false,
        ),
    );
    // The way in: dark down the opening.
    shapes::add(
        &mut liner,
        lathe(
            DVec3::new(0.0, tall - 0.0148, 0.0) / 0.35,
            DVec3::Y,
            &[(0.0, m(0.158)), (m(0.002), m(0.158))],
            24,
            false,
        ),
    );
    put(
        &mut parts,
        Part::new("LitterBins", shell, Material::Plastic, BIN).colliding(),
    );
    put(
        &mut parts,
        Part::new("LitterBinLiners", liner, Material::Plastic, LINER),
    );
    Fixture {
        parts,
        points: Vec::new(),
        lights: Vec::new(),
    }
}
