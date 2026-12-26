//! An underground metro station's box (`StationStyle::Underground`),
//! checked against photos of real metro stations, look and feel only: a
//! coffered concrete vault over the tracks and both platforms, springing
//! from a wall behind each platform's back, lit softly from below by a
//! trough of light along each back; an end wall at each end of the
//! platforms with the tracks' tunnel through it, and at the far end a
//! bank of two escalators rising from each platform into its own lit
//! shaft.

use axcenity_core::{Color3, Material};
use axcenity_mesh_edit::profile::Body;
use glam::{DVec2, DVec3};

use super::metro::DEPTH;
use super::{BURY, Piece, Side, face, fan, put, rows, skin, strip, u};
use crate::paths::PathSettings;
use crate::rail::frame_at;
use crate::street_kit::shapes;

/// The vault's rise over its half span, and how high over the platforms it
/// springs (the troughs' wall).
const RISE: f64 = 0.68;
const SPRING: f64 = 1.0;
/// Metres along and across each coffer, its rib's width, the slope of its
/// sides (seen from below) and how deep it goes.
const COFFER: f64 = 1.4;
const RIB: f64 = 0.14;
const BEVEL: f64 = 0.16;
const COFFER_DEEP: f64 = 0.22;
/// The trough of light along each platform's back: its height, how deep.
const TROUGH: f64 = 0.95;
const TROUGH_DEEP: f64 = 0.55;
/// Metres either side of the outer tracks' middles to the tunnels' walls,
/// and their roof over the rails' tops; how far each tunnel is drawn.
const TUNNEL_SIDE: f64 = 2.1;
const TUNNEL_TOP: f64 = 4.7;
const TUNNEL_LONG: f64 = 40.0;
/// Where a platform has none: metres past the outer track's middle to the
/// vault's foot.
const NO_PLATFORM: f64 = 2.4;
/// The escalators: each one's steps' width, the balustrades' width, the
/// flat landing at their foot, their slope, the height their steps pass
/// the end wall at, each step's tread, and how far up the shaft they run.
const STEP_WIDE: f64 = 1.0;
const BALUSTRADE: f64 = 0.16;
const LANDING: f64 = 1.2;
const SLOPE: f64 = 30.0;
const AT_WALL: f64 = 1.2;
const TREAD: f64 = 0.4;
const SHAFT_LONG: f64 = 14.0;
/// Metres back from the platform's edge to the bank's near side, and how
/// high its shaft's mouth is over the platform.
const BANK_AT: f64 = 1.35;
const SHAFT_HIGH: f64 = 3.6;
/// Metres between the lights along each trough.
const LIGHT_PITCH: f64 = 9.0;

const VAULT: Color3 = Color3::new(0.66, 0.63, 0.58);
const WALL: Color3 = Color3::new(0.5, 0.48, 0.45);
const TUNNEL: Color3 = Color3::new(0.26, 0.25, 0.24);
pub(super) const UPLIGHT: Color3 = Color3::new(1.0, 0.88, 0.68);
const STEPS: Color3 = Color3::new(0.24, 0.24, 0.25);
const STAINLESS: Color3 = Color3::new(0.74, 0.74, 0.73);
const HANDRAIL: Color3 = Color3::new(0.05, 0.05, 0.05);

/// The station's cross-section: the line's x (units right of it) of the
/// vault's two feet, where it springs, its rise, the platforms' top and
/// the tracks' outer middles; all heights over the line.
struct Section {
    left: f64,
    right: f64,
    spring: f64,
    rise: f64,
    floor: f64,
    tracks: (f64, f64),
    rail_top: f64,
    /// Arc lengths along the vault from its right foot, by angle.
    arc: Vec<(f64, f64)>,
}

impl Section {
    fn new(path: &PathSettings, sides: &[Side]) -> Option<Section> {
        let middles = crate::rail::track_middles(path);
        let lowest = middles.iter().copied().fold(f64::MAX, f64::min);
        let highest = middles.iter().copied().fold(f64::MIN, f64::max);
        let floor = sides.first()?.full;
        let foot = |side: f64| {
            sides.iter().find(|p| p.side == side).map_or_else(
                || if side > 0.0 { highest } else { lowest } + side * u(NO_PLATFORM),
                |p| p.x(DEPTH),
            )
        };
        let (left, right) = (foot(-1.0), foot(1.0));
        let half = (right - left) / 2.0;
        let mut section = Section {
            left,
            right,
            spring: floor + u(SPRING),
            rise: half * RISE,
            floor,
            tracks: (lowest, highest),
            rail_top: crate::rail::rail_top(path),
            arc: Vec::new(),
        };
        let mut total = 0.0;
        let mut last = section.at(0.0, 0.0);
        section.arc.push((0.0, 0.0));
        for k in 1..=400 {
            let t = std::f64::consts::PI * k as f64 / 400.0;
            let p = section.at(t, 0.0);
            total += (p - last).length();
            last = p;
            section.arc.push((t, total));
        }
        Some(section)
    }

    fn middle(&self) -> f64 {
        (self.left + self.right) / 2.0
    }

    fn half(&self) -> f64 {
        (self.right - self.left) / 2.0
    }

    /// The vault's way out (in x and height) at angle `t`, 0 at its right
    /// foot to π at its left.
    fn out(&self, t: f64) -> DVec2 {
        DVec2::new(t.cos() / self.half(), t.sin() / self.rise).normalize_or_zero()
    }

    /// The point at angle `t` of the vault, `deep` units out from its face.
    fn at(&self, t: f64, deep: f64) -> DVec2 {
        DVec2::new(
            self.middle() + self.half() * t.cos(),
            self.spring + self.rise * t.sin(),
        ) + self.out(t) * deep
    }

    fn length(&self) -> f64 {
        self.arc.last().map_or(0.0, |a| a.1)
    }

    /// The angle `share` (0 to 1) of the way round the vault's face.
    fn angle(&self, share: f64) -> f64 {
        let want = share.clamp(0.0, 1.0) * self.length();
        let k = self
            .arc
            .partition_point(|a| a.1 < want)
            .clamp(1, self.arc.len() - 1);
        let ((t0, s0), (t1, s1)) = (self.arc[k - 1], self.arc[k]);
        t0 + (t1 - t0) * ((want - s0) / (s1 - s0).max(1e-9))
    }

    /// The vault's half width (from its middle) at height `y` over the line.
    fn width_at(&self, y: f64) -> f64 {
        if y <= self.spring {
            self.half()
        } else {
            let k = ((y - self.spring) / self.rise).clamp(0.0, 1.0);
            self.half() * (1.0 - k * k).max(0.0).sqrt()
        }
    }

    fn crown(&self) -> f64 {
        self.spring + self.rise
    }
}

/// The station's vault, its walls, troughs, end walls, tunnels and
/// escalators, along `line` (its points `alongs` along it) from `from`
/// to `to`.
pub(super) fn lay(
    path: &PathSettings,
    line: &[DVec3],
    alongs: &[f64],
    (from, to): (f64, f64),
    sides: &[Side],
    pieces: &mut Vec<Piece>,
) {
    let Some(section) = Section::new(path, sides) else {
        return;
    };
    let point = |along: f64, q: DVec2| {
        frame_at(line, alongs, along).map(|(p, _, right, _)| p + right * q.x + DVec3::Y * q.y)
    };
    // The coffered vault, cell by cell.
    let mut vault = Body::default();
    let across = (section.length() / u(COFFER)).round().max(3.0) as usize;
    let along = ((to - from) / u(COFFER)).round().max(1.0) as usize;
    let (rib_u, rib_v) = (u(RIB / 2.0) / section.length(), u(RIB / 2.0));
    let (bevel_u, bevel_v) = (u(BEVEL) / section.length(), u(BEVEL));
    for j in 0..along {
        let (v0, v1) = (
            from + (to - from) * j as f64 / along as f64,
            from + (to - from) * (j + 1) as f64 / along as f64,
        );
        for i in 0..across {
            let (u0, u1) = (i as f64 / across as f64, (i + 1) as f64 / across as f64);
            let corner = |s: f64, a: f64, deep: f64| point(a, section.at(section.angle(s), deep));
            let rect = |inset_u: f64, inset_v: f64, deep: f64| {
                [
                    corner(u0 + inset_u, v0 + inset_v, deep),
                    corner(u1 - inset_u, v0 + inset_v, deep),
                    corner(u1 - inset_u, v1 - inset_v, deep),
                    corner(u0 + inset_u, v1 - inset_v, deep),
                ]
            };
            let (Some(outer), Some(rim), Some(inner)) = (
                rect(0.0, 0.0, 0.0).into_iter().collect::<Option<Vec<_>>>(),
                rect(rib_u, rib_v, 0.0)
                    .into_iter()
                    .collect::<Option<Vec<_>>>(),
                rect(rib_u + bevel_u, rib_v + bevel_v, u(COFFER_DEEP))
                    .into_iter()
                    .collect::<Option<Vec<_>>>(),
            ) else {
                continue;
            };
            let mid = section.out(section.angle((u0 + u1) / 2.0));
            let Some((_, _, right, _)) = frame_at(line, alongs, (v0 + v1) / 2.0) else {
                continue;
            };
            let inwards = -(right * mid.x + DVec3::Y * mid.y);
            let (s0, s1) = (u0 * section.length(), u1 * section.length());
            let uv = [[v0, s0], [v0, s1], [v1, s1], [v1, s0]];
            for k in 0..4 {
                let l = (k + 1) % 4;
                face(
                    &mut vault,
                    [outer[k], outer[l], rim[l], rim[k]],
                    uv,
                    inwards,
                    u(2.0),
                );
                face(
                    &mut vault,
                    [rim[k], rim[l], inner[l], inner[k]],
                    uv,
                    inwards,
                    u(2.0),
                );
            }
            face(
                &mut vault,
                [inner[0], inner[1], inner[2], inner[3]],
                uv,
                inwards,
                u(2.0),
            );
        }
    }
    put(pieces, "StationVault", vault, (Material::Concrete, VAULT));
    // Below the vault's feet: the wall behind each platform, up from its
    // floor, or from under the track where there's none.
    let rows = rows(line, alongs, from, to);
    let (mut walls, mut troughs, mut glow) = (Body::default(), Body::default(), Body::default());
    for (x, side) in [(section.right, 1.0), (section.left, -1.0)] {
        let platform = sides.iter().any(|p| p.side == side);
        let bottom = if platform { section.floor } else { -BURY };
        skin(&mut walls, &rows, x, -side, section.spring, bottom, u(2.0));
        if platform {
            // The trough along its foot, its top lit.
            let front = x - side * u(TROUGH_DEEP);
            strip(
                &mut troughs,
                &rows,
                (front, x),
                section.floor + u(TROUGH),
                section.floor,
                u(2.0),
            );
            strip(
                &mut glow,
                &rows,
                (front + side * u(0.08), x - side * u(0.08)),
                section.floor + u(TROUGH + 0.012),
                section.floor + u(TROUGH),
                u(2.0),
            );
        }
    }
    put(pieces, "StationWalls", walls, (Material::Concrete, WALL));
    put(
        pieces,
        "StationTroughs",
        troughs,
        (Material::Concrete, WALL),
    );
    put(pieces, "StationUplights", glow, (Material::Neon, UPLIGHT));
    // The end walls, the tracks' tunnel through each, and at the far end
    // each platform's escalator shaft.
    let portal = (
        section.tracks.0 - u(TUNNEL_SIDE),
        section.tracks.1 + u(TUNNEL_SIDE),
        -BURY,
        section.rail_top + u(TUNNEL_TOP),
    );
    let mut ends = Body::default();
    let mut shafts = Vec::new();
    for (at, inwards) in [(from, 1.0), (to, -1.0)] {
        let mut holes = vec![portal];
        if inwards < 0.0 {
            for p in sides {
                let (a, b) = (p.x(BANK_AT), p.x(BANK_AT + bank_wide()));
                shafts.push((p, a.min(b), a.max(b)));
                holes.push((
                    a.min(b),
                    a.max(b),
                    section.floor,
                    section.floor + u(SHAFT_HIGH),
                ));
            }
        }
        end_wall(
            &mut ends, &section, &point, line, alongs, at, inwards, &holes,
        );
    }
    put(pieces, "StationEndWalls", ends, (Material::Concrete, WALL));
    // The tracks' tunnels, a little way on from each end.
    let mut tunnels = Body::default();
    for (a, b) in [(from - u(TUNNEL_LONG), from), (to, to + u(TUNNEL_LONG))] {
        let rows = rows_within(line, alongs, a, b);
        for (x, side) in [(portal.0, -1.0), (portal.1, 1.0)] {
            skin(&mut tunnels, &rows, x, -side, portal.3, portal.2, u(2.0));
        }
        strip(
            &mut tunnels,
            &rows,
            (portal.0, portal.1),
            portal.3 + u(0.3),
            portal.3,
            u(2.0),
        );
    }
    put(
        pieces,
        "StationTunnels",
        tunnels,
        (Material::Concrete, TUNNEL),
    );
    // Each bank of escalators, and the lit shaft it rises into.
    let mut shaft = Body::default();
    let mut lit = Body::default();
    let rise = SLOPE.to_radians().tan();
    for &(p, x0, x1) in &shafts {
        let rows = rows_within(line, alongs, to, to + u(SHAFT_LONG));
        let floor = |s: f64| section.floor + (s - to) * rise;
        let roof = |s: f64| section.floor + u(SHAFT_HIGH) + (s - to) * rise;
        skin(&mut shaft, &rows, x0, 1.0, roof, floor, u(2.0));
        skin(&mut shaft, &rows, x1, -1.0, roof, floor, u(2.0));
        strip(
            &mut shaft,
            &rows,
            (x0, x1),
            |s: f64| roof(s) + u(0.2),
            roof,
            u(2.0),
        );
        let middle = (x0 + x1) / 2.0;
        strip(
            &mut lit,
            &rows,
            (middle - u(0.3), middle + u(0.3)),
            |s: f64| roof(s) - u(0.01),
            |s: f64| roof(s) - u(0.03),
            u(2.0),
        );
        // Its far end shut.
        let end = to + u(SHAFT_LONG);
        if let (Some(a), Some(b), Some(c), Some(d)) = (
            point(end, DVec2::new(x0, floor(end))),
            point(end, DVec2::new(x1, floor(end))),
            point(end, DVec2::new(x1, roof(end))),
            point(end, DVec2::new(x0, roof(end))),
        ) && let Some((_, way, _, _)) = frame_at(line, alongs, end)
        {
            fan(&mut shaft, &[a, b, c, d], -way);
        }
        escalators(p, to, pieces);
    }
    put(pieces, "StationShafts", shaft, (Material::Concrete, WALL));
    put(pieces, "StationShaftLights", lit, (Material::Neon, UPLIGHT));
}

/// How wide a bank of two escalators is, balustrades and all, metres.
fn bank_wide() -> f64 {
    2.0 * STEP_WIDE + 3.0 * BALUSTRADE
}

/// Steps along `line` from `a` to `b`, only where the line is.
fn rows_within(line: &[DVec3], alongs: &[f64], a: f64, b: f64) -> Vec<super::Row> {
    let total = alongs.last().copied().unwrap_or(0.0);
    let (a, b) = (a.clamp(0.0, total), b.clamp(0.0, total));
    if b - a < u(0.5) {
        return Vec::new();
    }
    rows(line, alongs, a, b)
}

/// An end wall across the station `at` along the line, facing `inwards`
/// (+1 toward the line's end), with `holes` (from and to across, from and
/// to up, units) through it.
#[allow(clippy::too_many_arguments)]
fn end_wall(
    body: &mut Body,
    section: &Section,
    point: &impl Fn(f64, DVec2) -> Option<DVec3>,
    line: &[DVec3],
    alongs: &[f64],
    at: f64,
    inwards: f64,
    holes: &[(f64, f64, f64, f64)],
) {
    let Some((_, way, _, _)) = frame_at(line, alongs, at) else {
        return;
    };
    let facing = way * inwards;
    // Bands up the wall, split where a hole starts or stops.
    let mut levels: Vec<f64> = (0..=48)
        .map(|k| -BURY + (section.crown() + u(COFFER_DEEP) + BURY) * k as f64 / 48.0)
        .collect();
    for h in holes {
        levels.extend([h.2, h.3]);
    }
    levels.sort_by(f64::total_cmp);
    levels.dedup_by(|a, b| (*a - *b).abs() < 1e-6);
    let width = |y: f64| section.width_at(y.min(section.crown())) + u(COFFER_DEEP);
    for pair in levels.windows(2) {
        let (y0, y1) = (pair[0], pair[1]);
        let mid = (y0 + y1) / 2.0;
        let mut cuts: Vec<(f64, f64)> = holes
            .iter()
            .filter(|h| mid > h.2 && mid < h.3)
            .map(|h| (h.0, h.1))
            .collect();
        cuts.sort_by(|a, b| a.0.total_cmp(&b.0));
        let (w0, w1) = (width(y0), width(y1));
        let c = section.middle();
        // Each stretch between the holes, its outer ends on the vault.
        let mut start = (c - w0, c - w1);
        let mut spans = Vec::new();
        for (a, b) in cuts {
            spans.push((start, (a, a)));
            start = (b, b);
        }
        spans.push((start, (c + w0, c + w1)));
        for ((a0, a1), (b0, b1)) in spans {
            if b0 - a0 < 1e-6 && b1 - a1 < 1e-6 {
                continue;
            }
            let corners = [
                point(at, DVec2::new(a0, y0)),
                point(at, DVec2::new(b0, y0)),
                point(at, DVec2::new(b1, y1)),
                point(at, DVec2::new(a1, y1)),
            ];
            if let [Some(p0), Some(p1), Some(p2), Some(p3)] = corners {
                face(
                    body,
                    [p0, p1, p2, p3],
                    [[a0, y0], [b0, y0], [b1, y1], [a1, y1]],
                    facing,
                    u(2.0),
                );
            }
        }
    }
}

/// A bank of two escalators on platform `p`, rising from a landing on
/// it toward the station's end `to` and on up through the end wall:
/// ribbed steps, stainless balustrades with black handrails, and the
/// truss under them.
fn escalators(p: &Side, to: f64, pieces: &mut Vec<Piece>) {
    let rise = SLOPE.to_radians().tan();
    let start = to - u(LANDING + AT_WALL / rise);
    let end = to + u(SHAFT_LONG - 1.0);
    let Some((way, out)) = p.axes(start) else {
        return;
    };
    let foot = |s: f64, x: f64| p.point(start, x, 0.0).map(|q| q + way * (s - start));
    // How high a step's nose is `s` along: flat over the landing, then up.
    let height = |s: f64| (s - start - u(LANDING)).max(0.0) * rise;
    let slope = (way + DVec3::Y * rise).normalize();
    let normal = slope.cross(out).normalize() * if slope.cross(out).y < 0.0 { -1.0 } else { 1.0 };
    let (mut steps, mut sides, mut rails, mut truss) = (
        Body::default(),
        Body::default(),
        Body::default(),
        Body::default(),
    );
    for lane in 0..2 {
        let x = BANK_AT + BALUSTRADE + lane as f64 * (STEP_WIDE + BALUSTRADE) + STEP_WIDE / 2.0;
        // The landing's comb plate, then a step a tread long each.
        if let Some(q) = foot(start + u(LANDING / 2.0), x) {
            shapes::add(
                &mut steps,
                shapes::bevel_box(
                    q + DVec3::Y * u(0.008),
                    [way, DVec3::Y, out],
                    [u(LANDING / 2.0), u(0.008), u(STEP_WIDE / 2.0)],
                    0.0,
                    false,
                ),
            );
        }
        let mut s = start + u(LANDING);
        while s < end {
            let top = height(s) + u(TREAD) * rise;
            if let Some(q) = foot(s + u(TREAD / 2.0), x) {
                shapes::add(
                    &mut steps,
                    shapes::bevel_box(
                        q + DVec3::Y * (top - u(TREAD) * rise / 2.0),
                        [way, DVec3::Y, out],
                        [
                            u(TREAD / 2.0 - 0.005),
                            u(TREAD) * rise / 2.0,
                            u(STEP_WIDE / 2.0),
                        ],
                        u(0.006),
                        false,
                    ),
                );
            }
            s += u(TREAD);
        }
    }
    for k in 0..3 {
        let x = BANK_AT + BALUSTRADE / 2.0 + k as f64 * (STEP_WIDE + BALUSTRADE);
        let (Some(low), Some(bend), Some(high)) = (
            foot(start - u(0.3), x),
            foot(start + u(LANDING), x),
            foot(end, x).map(|q| q + DVec3::Y * height(end)),
        ) else {
            continue;
        };
        // Its flat end over the landing, and its length up the slope.
        shapes::add(
            &mut sides,
            shapes::bevel_box(
                (low + bend) / 2.0 + DVec3::Y * u(0.48),
                [way, DVec3::Y, out],
                [(bend - low).length() / 2.0, u(0.48), u(BALUSTRADE / 2.0)],
                u(0.03),
                false,
            ),
        );
        shapes::add(
            &mut sides,
            shapes::bevel_box(
                (bend + high) / 2.0 + normal * u(0.45),
                [slope, normal, out],
                [(high - bend).length() / 2.0, u(0.5), u(BALUSTRADE / 2.0)],
                u(0.03),
                false,
            ),
        );
        let up = DVec3::Y * u(1.0);
        shapes::add(
            &mut rails,
            shapes::tube(
                &[
                    low + up - DVec3::Y * u(0.1),
                    low + up + way * u(0.12),
                    bend + up,
                    bend + up + slope * u(0.6) + DVec3::Y * u(0.05),
                    high + normal * u(0.98),
                ],
                u(0.035),
                8,
            ),
        );
    }
    // The truss under the whole bank, below its steps.
    let x = BANK_AT + bank_wide() / 2.0;
    if let (Some(bend), Some(high)) = (
        foot(start + u(LANDING), x),
        foot(end, x).map(|q| q + DVec3::Y * height(end)),
    ) {
        shapes::add(
            &mut truss,
            shapes::bevel_box(
                (bend + high) / 2.0 - normal * u(0.55),
                [slope, normal, out],
                [(high - bend).length() / 2.0, u(0.55), u(bank_wide() / 2.0)],
                u(0.02),
                false,
            ),
        );
    }
    put(pieces, "EscalatorSteps", steps, (Material::Metal, STEPS));
    put(
        pieces,
        "EscalatorBalustrades",
        sides,
        (Material::Metal, STAINLESS),
    );
    put(
        pieces,
        "EscalatorHandrails",
        rails,
        (Material::Rubber, HANDRAIL),
    );
    put(
        pieces,
        "EscalatorTruss",
        truss,
        (Material::Metal, STAINLESS),
    );
}

/// Where the station's lights hang (units, in the world): over each
/// platform's trough every few metres, and up each escalator shaft.
pub(super) fn lights(
    path: &PathSettings,
    line: &[DVec3],
    alongs: &[f64],
    (from, to): (f64, f64),
    sides: &[Side],
) -> Vec<DVec3> {
    let Some(section) = Section::new(path, sides) else {
        return Vec::new();
    };
    let mut lights = Vec::new();
    let count = ((to - from) / u(LIGHT_PITCH)).round().max(1.0) as usize;
    for p in sides {
        let x = p.x(DEPTH - TROUGH_DEEP / 2.0);
        for k in 0..count {
            let along = from + (to - from) * (k as f64 + 0.5) / count as f64;
            if let Some((q, _, right, _)) = frame_at(line, alongs, along) {
                lights.push(q + right * x + DVec3::Y * (section.floor + u(TROUGH + 0.5)));
            }
        }
        let middle = p.x(BANK_AT + bank_wide() / 2.0);
        let rise = SLOPE.to_radians().tan();
        for s in [3.0, 8.0, 13.0] {
            let along = to + u(s);
            if let Some((q, _, right, _)) = frame_at(line, alongs, along) {
                let y = section.floor + u(SHAFT_HIGH - 0.6) + u(s) * rise;
                lights.push(q + right * middle + DVec3::Y * y);
            }
        }
    }
    lights
}
