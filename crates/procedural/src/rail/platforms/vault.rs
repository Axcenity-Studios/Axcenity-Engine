//! An underground metro station's box (`StationStyle::Underground`),
//! checked against photos of real metro stations, look and feel only: a
//! coffered concrete vault over the tracks and both platforms, springing
//! from a panelled wall behind each platform's back, washed evenly from
//! its foot by lights hidden behind a ledge along each back and in a
//! walkway between the tracks; a dark track bed; an end wall at each end
//! with the tracks' tunnel through it, shut off dark a way on; and at the
//! far end a mezzanine across the vault with a bank of two escalators
//! down from its edge to each platform.

use axcenity_core::{Color3, Material};
use axcenity_mesh_edit::profile::Body;
use glam::{DVec2, DVec3};

use super::metro::DEPTH;
use super::{BURY, Piece, Side, StationLamp, face, put, rows, skin, strip, u};
use crate::paths::PathSettings;
use crate::rail::frame_at;
use crate::street_kit::shapes;

/// The vault's rise over its half span, and how high over the platforms it
/// springs (the troughs' wall).
const RISE: f64 = 0.84;
const SPRING: f64 = 2.4;
/// Metres along and across each coffer, its rib's width, the slope of its
/// sides (seen from below) and how deep it goes.
const COFFER: f64 = 1.8;
const RIB: f64 = 0.22;
const BEVEL: f64 = 0.26;
const COFFER_DEEP: f64 = 0.38;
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
/// flat landing at their foot, their slope and each step's tread.
const STEP_WIDE: f64 = 1.0;
const BALUSTRADE: f64 = 0.16;
const LANDING: f64 = 1.2;
const SLOPE: f64 = 30.0;
const TREAD: f64 = 0.4;
/// Metres back from the platform's edge to the bank's near side.
const BANK_AT: f64 = 0.75;
/// The mezzanines across each end: how far it reaches in from the end
/// wall, how high its floor is over the platforms, how thick it is, and
/// its parapet's height.
const MEZZANINE_LONG: f64 = 6.0;
const MEZZANINE_HIGH: f64 = 3.4;
const MEZZANINE_THICK: f64 = 0.5;
const PARAPET: f64 = 1.05;
/// How thick the end walls are, metres.
const END_THICK: f64 = 0.4;
/// The walkway between two tracks: its width, and how high its top is
/// over the rails' tops (below a car's floor).
const WALKWAY: f64 = 0.8;
const WALKWAY_TOP: f64 = 0.05;
/// How far apart the lights washing the vault are, metres: few enough,
/// with their reach, that the far end down a long view stays within the
/// renderer's 64 lights to a screen tile (with more, the farthest were
/// dropped and the far end went dark). The farthest are dropped all the
/// same; the mezzanines' lit bands are what show from far off.
const WASH_PITCH: f64 = 8.0;
/// How far across the vault the hidden lights aim (tan of the lean from
/// upright): toward the far side, so the wall each one hides behind is
/// out of its own beam and lit evenly from across the vault instead.
const AIM_ACROSS: f64 = 1.2;
/// How strong the lights washing the vault are.
const WASH: f64 = 14.0;
/// The lamps onto the lower wall panels: how far out from the wall and
/// how high over the platform they hang (metres), and how strong.
const PANEL_LAMP_OUT: f64 = 1.4;
const PANEL_LAMP_UP: f64 = 2.4;
const PANEL_LAMP: f64 = 1.1;
/// How far apart the lamps onto the panels are, metres.
const PANEL_PITCH: f64 = 4.5;
/// How strong the lamps over a mezzanine's deck are.
const DECK_LAMP: f64 = 3.5;
/// The lamps onto a mezzanine's front: how far out from it (metres)
/// and how strong.
const FRONT_LAMP_OUT: f64 = 2.5;
const FRONT_LAMP: f64 = 1.8;

const VAULT: Color3 = Color3::new(0.66, 0.63, 0.58);
const WALL: Color3 = Color3::new(0.5, 0.48, 0.45);
const TUNNEL: Color3 = Color3::new(0.26, 0.25, 0.24);
const DARK: Color3 = Color3::new(0.01, 0.01, 0.01);
const BED: Color3 = Color3::new(0.11, 0.105, 0.1);
const WALKWAY_GREY: Color3 = Color3::new(0.55, 0.54, 0.52);
const WALKWAY_GLOW: Color3 = Color3::new(0.78, 0.72, 0.6);
const STEPS: Color3 = Color3::new(0.24, 0.24, 0.25);
const STAINLESS: Color3 = Color3::new(0.74, 0.74, 0.73);
/// The escalators' side panels: dark bronze, as the photo's.
const CLADDING: Color3 = Color3::new(0.09, 0.08, 0.07);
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
            cell(&mut vault, [&outer, &rim, &inner], uv, inwards);
        }
    }
    // Behind each platform, from its ledge up to where the vault springs,
    // a row of panels sunk as the coffers are, each under a coffer.
    for p in sides {
        let x = if p.side > 0.0 {
            section.right
        } else {
            section.left
        };
        let (y0, y1) = (section.floor + u(TROUGH), section.spring);
        for j in 0..along {
            let (v0, v1) = (
                from + (to - from) * j as f64 / along as f64,
                from + (to - from) * (j + 1) as f64 / along as f64,
            );
            let corners = |inset_v: f64, inset_y: f64, deep: f64| {
                [
                    point(v0 + inset_v, DVec2::new(x + p.side * deep, y0 + inset_y)),
                    point(v1 - inset_v, DVec2::new(x + p.side * deep, y0 + inset_y)),
                    point(v1 - inset_v, DVec2::new(x + p.side * deep, y1 - inset_y)),
                    point(v0 + inset_v, DVec2::new(x + p.side * deep, y1 - inset_y)),
                ]
                .into_iter()
                .collect::<Option<Vec<_>>>()
            };
            let (Some(outer), Some(rim), Some(inner)) = (
                corners(0.0, 0.0, 0.0),
                corners(rib_v, rib_v, 0.0),
                corners(rib_v + bevel_v, rib_v + bevel_v, u(COFFER_DEEP)),
            ) else {
                continue;
            };
            let Some((_, _, right, _)) = frame_at(line, alongs, (v0 + v1) / 2.0) else {
                continue;
            };
            let uv = [[v0, y0], [v1, y0], [v1, y1], [v0, y1]];
            cell(&mut vault, [&outer, &rim, &inner], uv, -right * p.side);
        }
    }
    put(pieces, "StationVault", vault, (Material::Concrete, VAULT));
    // Below the vault's feet: the wall behind each platform, up from its
    // floor, or from under the track where there's none.
    let rows = rows(line, alongs, from, to);
    let (mut walls, mut troughs) = (Body::default(), Body::default());
    for (x, side) in [(section.right, 1.0), (section.left, -1.0)] {
        let platform = sides.iter().any(|p| p.side == side);
        if platform {
            // Behind the panels, and the ledge along its foot, whose
            // lights are hidden behind its lip.
            skin(
                &mut walls,
                &rows,
                x + side * u(COFFER_DEEP),
                -side,
                section.spring,
                section.floor,
                u(2.0),
            );
            let front = x - side * u(TROUGH_DEEP);
            strip(
                &mut troughs,
                &rows,
                (front, x),
                section.floor + u(TROUGH),
                section.floor,
                u(2.0),
            );
        } else {
            skin(&mut walls, &rows, x, -side, section.spring, -BURY, u(2.0));
        }
    }
    put(pieces, "StationWalls", walls, (Material::Concrete, WALL));
    put(
        pieces,
        "StationTroughs",
        troughs,
        (Material::Concrete, WALL),
    );
    bed(&section, &rows, path, sides, pieces);
    // The end walls, each with the tracks' tunnel through it.
    let portal = (
        section.tracks.0 - u(TUNNEL_SIDE),
        section.tracks.1 + u(TUNNEL_SIDE),
        -BURY,
        section.rail_top + u(TUNNEL_TOP),
    );
    let mut ends = Body::default();
    for (at, inwards) in [(from, 1.0), (to, -1.0)] {
        end_wall(
            &mut ends,
            &section,
            &point,
            line,
            alongs,
            at,
            inwards,
            &[portal],
        );
    }
    put(pieces, "StationEndWalls", ends, (Material::Concrete, WALL));
    // The tracks' tunnels, a little way on from each end, shut off dark
    // where they stop.
    let (mut tunnels, mut dark) = (Body::default(), Body::default());
    for (a, b, end) in [
        (from - u(TUNNEL_LONG), from, from - u(TUNNEL_LONG)),
        (to, to + u(TUNNEL_LONG), to + u(TUNNEL_LONG)),
    ] {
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
        // A dark plug filling the bore where it stops (a flat cap with
        // no depth along the line would not be drawn).
        let plug = if end < from {
            rows_within(line, alongs, end, end + u(1.0))
        } else {
            rows_within(line, alongs, end - u(1.0), end)
        };
        strip(
            &mut dark,
            &plug,
            (portal.0, portal.1),
            portal.3,
            portal.2,
            u(2.0),
        );
    }
    put(
        pieces,
        "StationTunnels",
        tunnels,
        (Material::Concrete, TUNNEL),
    );
    put(
        pieces,
        "StationTunnelEnds",
        dark,
        (Material::SmoothPlastic, DARK),
    );
    // A mezzanine across the vault at the far end, and from its edge a
    // bank of escalators down to each platform.
    for (end, inwards) in [(from, 1.0), (to, -1.0)] {
        mezzanine(&section, line, alongs, (end, inwards), sides, pieces);
        for p in sides {
            let (start, top) = escalator_span(end, inwards);
            escalators(p, (start, top), u(MEZZANINE_HIGH), pieces);
        }
    }
}

/// One coffer or panel: its `outer` rim on the surface, `rim` inset by
/// its rib and `inner` sunk back, faces lit toward `inwards`.
fn cell(body: &mut Body, [outer, rim, inner]: [&[DVec3]; 3], uv: [[f64; 2]; 4], inwards: DVec3) {
    for k in 0..4 {
        let l = (k + 1) % 4;
        face(
            body,
            [outer[k], outer[l], rim[l], rim[k]],
            uv,
            inwards,
            u(2.0),
        );
        face(
            body,
            [rim[k], rim[l], inner[l], inner[k]],
            uv,
            inwards,
            u(2.0),
        );
    }
    face(
        body,
        [inner[0], inner[1], inner[2], inner[3]],
        uv,
        inwards,
        u(2.0),
    );
}

/// The track bed between the platforms (or the vault's feet), dark
/// concrete up round the ties, and between each two tracks a walkway
/// whose middle glows, a pale line down the station.
fn bed(
    section: &Section,
    rows: &[super::Row],
    path: &PathSettings,
    sides: &[Side],
    pieces: &mut Vec<Piece>,
) {
    let edge = |side: f64, foot: f64| {
        sides
            .iter()
            .find(|p| p.side == side)
            .map_or(foot, |p| p.x(0.0))
    };
    let (left, right) = (edge(-1.0, section.left), edge(1.0, section.right));
    let top = u(crate::rail::tie_top(path) - path.ties.size().1 * 0.5);
    let mut bed = Body::default();
    strip(&mut bed, rows, (left, right), top, -BURY, u(2.0));
    put(pieces, "StationTrackBed", bed, (Material::Concrete, BED));
    let middles = crate::rail::track_middles(path);
    let (mut walkway, mut glow) = (Body::default(), Body::default());
    for w in middles.windows(2) {
        let c = (w[0] + w[1]) / 2.0;
        let half = u(WALKWAY / 2.0);
        let high = section.rail_top + u(WALKWAY_TOP);
        strip(&mut walkway, rows, (c - half, c + half), high, top, u(1.0));
        // Its lit middle, a pale line the length of the station.
        strip(
            &mut glow,
            rows,
            (c - half * 0.6, c + half * 0.6),
            high + u(0.006),
            high,
            u(1.0),
        );
    }
    put(
        pieces,
        "StationWalkway",
        walkway,
        (Material::Concrete, WALKWAY_GREY),
    );
    put(
        pieces,
        "StationWalkwayGlow",
        glow,
        (Material::Neon, WALKWAY_GLOW),
    );
}

/// The mezzanine across the vault at `end`, reaching `inwards` (+1 toward
/// the line's end) `MEZZANINE_LONG` from it, its floor `MEZZANINE_HIGH` over the platforms, with a parapet along its
/// edge but where each platform's escalators come up.
fn mezzanine(
    section: &Section,
    line: &[DVec3],
    alongs: &[f64],
    (end, inwards): (f64, f64),
    sides: &[Side],
    pieces: &mut Vec<Piece>,
) {
    let edge = end + inwards * u(MEZZANINE_LONG);
    let floor = section.floor + u(MEZZANINE_HIGH);
    let half = section.width_at(floor) - u(0.05);
    let c = section.middle();
    let mut deck = Body::default();
    let span = rows_within(line, alongs, edge.min(end), edge.max(end));
    let under = floor - u(MEZZANINE_THICK);
    strip(&mut deck, &span, (c - half, c + half), floor, under, u(2.0));
    // Its underside, seen from the platforms.
    let at = |r: &super::Row, x: f64| r.at + r.right * x + DVec3::Y * under;
    for pair in span.windows(2) {
        let (a, b) = (&pair[0], &pair[1]);
        face(
            &mut deck,
            [
                at(a, c - half),
                at(a, c + half),
                at(b, c + half),
                at(b, c - half),
            ],
            [
                [a.along, 0.0],
                [a.along, 2.0 * half],
                [b.along, 2.0 * half],
                [b.along, 0.0],
            ],
            -DVec3::Y,
            u(2.0),
        );
    }
    put(pieces, "StationMezzanine", deck, (Material::Concrete, WALL));
    // The parapet, in stretches between the escalators' tops.
    let mut gaps: Vec<(f64, f64)> = sides
        .iter()
        .map(|p| {
            let (a, b) = (p.x(BANK_AT), p.x(BANK_AT + bank_wide()));
            (a.min(b), a.max(b))
        })
        .collect();
    gaps.sort_by(|a, b| a.0.total_cmp(&b.0));
    let mut stretches = Vec::new();
    let mut start = c - half;
    for (a, b) in gaps {
        stretches.push((start, a));
        start = b;
    }
    stretches.push((start, c + half));
    let rows_of = rows;
    let rows = rows_of(
        line,
        alongs,
        edge.min(edge - inwards * u(0.25)),
        edge.max(edge - inwards * u(0.25)),
    );
    // A lit band along the parapet's face and along the deck's, a hair
    // proud of them: lamps alone left the mezzanine dark from the far end
    // of the station, where the renderer keeps only the nearest 64 lights
    // a screen tile can see.
    let (near, far) = (edge + inwards * u(0.03), edge - inwards * u(0.01));
    let band_rows = rows_of(line, alongs, near.min(far), near.max(far));
    let mut parapet = Body::default();
    let mut glow = Body::default();
    for (a, b) in stretches.into_iter().filter(|(a, b)| b - a > u(0.1)) {
        strip(
            &mut parapet,
            &rows,
            (a, b),
            floor + u(PARAPET),
            floor,
            u(2.0),
        );
        strip(
            &mut glow,
            &band_rows,
            (a, b),
            floor + u(PARAPET - 0.04),
            floor + u(PARAPET - 0.16),
            u(1.0),
        );
    }
    strip(
        &mut glow,
        &band_rows,
        (c - half, c + half),
        under + u(0.2),
        under + u(0.08),
        u(1.0),
    );
    put(
        pieces,
        "StationMezzanineGlow",
        glow,
        (Material::Neon, WALKWAY_GLOW),
    );
    put(
        pieces,
        "StationMezzanineParapet",
        parapet,
        (Material::Concrete, VAULT),
    );
}

/// Where along the line the escalators stand (`from`, `to`: the
/// station's stretch, units), a metre clear each way: kept free of lamps,
/// pylons and benches.
pub(super) fn escalator_clear((from, to): (f64, f64)) -> Vec<(f64, f64)> {
    [(from, 1.0), (to, -1.0)]
        .into_iter()
        .map(|(end, inwards)| {
            let (a, b) = escalator_span(end, inwards);
            (a.min(b) - u(1.0), a.max(b) + u(1.0))
        })
        .collect()
}

/// Where a bank of escalators up to the mezzanine at `end` (its deck
/// reaching `inwards` from it) starts on the platform and where it
/// reaches the deck's edge, units along the line.
fn escalator_span(end: f64, inwards: f64) -> (f64, f64) {
    let rise = SLOPE.to_radians().tan();
    let top = end + inwards * u(MEZZANINE_LONG);
    (top + inwards * u(MEZZANINE_HIGH / rise + LANDING), top)
}

/// How wide a bank of two escalators is, balustrades and all, metres.
fn bank_wide() -> f64 {
    2.0 * STEP_WIDE + 3.0 * BALUSTRADE
}

/// How far along the line each light stands between `from` and `to`
/// (units): every `pitch` metres or so, half a pitch in from each end.
fn light_alongs(from: f64, to: f64, pitch: f64) -> Vec<f64> {
    let count = ((to - from) / u(pitch)).round().max(1.0) as usize;
    (0..count)
        .map(|k| from + (to - from) * (k as f64 + 0.5) / count as f64)
        .collect()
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
                let uv = [[a0, y0], [b0, y0], [b1, y1], [a1, y1]];
                face(body, [p0, p1, p2, p3], uv, facing, u(2.0));
                // Its back, a wall's thickness behind: a piece with no
                // depth at all along the line is never drawn.
                let back = -facing * u(END_THICK);
                let behind = [p0 + back, p1 + back, p2 + back, p3 + back];
                face(body, behind, uv, -facing, u(2.0));
            }
        }
    }
}

/// A bank of two escalators on platform `p`, rising from a landing on
/// it at `start` along the line to `high` (units) over it at `end`, the
/// mezzanine's edge: ribbed steps, stainless balustrades with black
/// handrails, and the truss under them.
fn escalators(p: &Side, (start, end): (f64, f64), high: f64, pieces: &mut Vec<Piece>) {
    let rise = SLOPE.to_radians().tan();
    let Some((way, out)) = p.axes(start) else {
        return;
    };
    // Up toward `end`, whichever way along the line that is; `t` below is
    // how far from `start`.
    let way = way * (end - start).signum();
    let length = (end - start).abs();
    let foot = |t: f64, x: f64| p.point(start, x, 0.0).map(|q| q + way * t);
    // How high a step's nose is `t` along: flat over the landing, then up.
    let height = |t: f64| ((t - u(LANDING)).max(0.0) * rise).min(high);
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
        if let Some(q) = foot(u(LANDING / 2.0), x) {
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
        let mut t = u(LANDING);
        while t < length {
            let top = height(t) + u(TREAD) * rise;
            if let Some(q) = foot(t + u(TREAD / 2.0), x) {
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
            t += u(TREAD);
        }
    }
    for k in 0..3 {
        let x = BANK_AT + BALUSTRADE / 2.0 + k as f64 * (STEP_WIDE + BALUSTRADE);
        let (Some(low), Some(bend), Some(high)) = (
            foot(-u(0.3), x),
            foot(u(LANDING), x),
            foot(length, x).map(|q| q + DVec3::Y * height(length)),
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
                    // In from under the newel at the foot, round it...
                    low + up * 0.72 + way * u(0.12),
                    low + up * 0.78 - way * u(0.08),
                    low + up - way * u(0.02),
                    low + up + way * u(0.12),
                    bend + up,
                    bend + up + slope * u(0.6) + DVec3::Y * u(0.05),
                    high + normal * u(0.98),
                    // ...and round the top newel, back in under it.
                    high + normal * u(0.98) + way * u(0.25),
                    high + normal * u(0.82) + way * u(0.33),
                    high + normal * u(0.72) + way * u(0.2),
                ],
                u(0.035),
                8,
            ),
        );
    }
    // The truss under the whole bank, below its steps.
    let x = BANK_AT + bank_wide() / 2.0;
    if let (Some(bend), Some(high)) = (
        foot(u(LANDING), x),
        foot(length, x).map(|q| q + DVec3::Y * height(length)),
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
        (Material::Metal, CLADDING),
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

/// Where the station's lights stand (units, in the world), which way
/// each shines and how: hidden behind each platform's ledge, every few
/// metres, turned up across the vault to wash it from its foot; nearer
/// in, over each platform, wide lamps turned onto the lower wall panels
/// and the floor, so the panels are the brightest thing in the station
/// and the tile shows warm; and over each mezzanine's deck. None stands
/// where an escalator does.
pub(super) fn lights(
    path: &PathSettings,
    line: &[DVec3],
    alongs: &[f64],
    (from, to): (f64, f64),
    sides: &[Side],
) -> Vec<StationLamp> {
    let Some(section) = Section::new(path, sides) else {
        return Vec::new();
    };
    // Where the escalators stand along the line, a metre clear each way.
    let banks = escalator_clear((from, to));
    let clear = |along: f64| banks.iter().all(|&(a, b)| along < a || along > b);
    let mut lights = Vec::new();
    for p in sides {
        let to_wall = (p.x(DEPTH) - p.x(0.0)).signum();
        for along in light_alongs(from, to, WASH_PITCH)
            .into_iter()
            .filter(|&s| clear(s))
        {
            let Some((q, _, right, _)) = frame_at(line, alongs, along) else {
                continue;
            };
            lights.push(StationLamp {
                at: q
                    + right * p.x(DEPTH - TROUGH_DEEP / 2.0)
                    + DVec3::Y * (section.floor + u(TROUGH - 0.1)),
                toward: (DVec3::Y - right * to_wall * AIM_ACROSS).normalize(),
                angle: 100.0,
                range: u(18.0),
                brightness: WASH,
            });
        }
        for along in light_alongs(from, to, PANEL_PITCH)
            .into_iter()
            .filter(|&s| clear(s))
        {
            let Some((q, _, right, _)) = frame_at(line, alongs, along) else {
                continue;
            };
            lights.push(StationLamp {
                at: q
                    + right * p.x(DEPTH - PANEL_LAMP_OUT)
                    + DVec3::Y * (section.floor + u(PANEL_LAMP_UP)),
                toward: (right * to_wall - DVec3::Y * 0.45).normalize(),
                angle: 160.0,
                range: u(6.0),
                brightness: PANEL_LAMP,
            });
        }
    }
    // Over each mezzanine's deck.
    let c = section.middle();
    let half = section.width_at(section.floor + u(MEZZANINE_HIGH));
    for (end, inwards) in [(from, 1.0), (to, -1.0)] {
        let deck = section.floor + u(MEZZANINE_HIGH);
        for k in [0.3, 0.75] {
            let along = end + inwards * u(MEZZANINE_LONG) * k;
            let Some((q, way, right, _)) = frame_at(line, alongs, along) else {
                continue;
            };
            for x in [c - half * 0.4, c + half * 0.4] {
                // Down onto the deck and back onto the end wall over it.
                lights.push(StationLamp {
                    at: q + right * x + DVec3::Y * (deck + u(2.6)),
                    toward: (-way * inwards * 0.6 - DVec3::Y).normalize(),
                    angle: 170.0,
                    range: u(10.0),
                    brightness: DECK_LAMP,
                });
            }
        }
        // Onto its front and parapet, from out over the tracks, so it
        // shows lit from the far end of the station.
        let along = end + inwards * u(MEZZANINE_LONG + FRONT_LAMP_OUT);
        if let Some((q, way, right, _)) = frame_at(line, alongs, along) {
            for x in [c - half * 0.5, c + half * 0.5] {
                lights.push(StationLamp {
                    at: q + right * x + DVec3::Y * (deck + u(1.2)),
                    toward: (-way * inwards - DVec3::Y * 0.2).normalize(),
                    angle: 120.0,
                    range: u(9.0),
                    brightness: FRONT_LAMP,
                });
            }
        }
    }
    lights
}
