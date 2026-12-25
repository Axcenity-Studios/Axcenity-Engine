//! A tunnel's bore: its concrete lining (a round-topped vault through a
//! hill, or a square box as built in a trench), a raised walkway each
//! side, a row of lamps along each wall, and a portal at each end where
//! the cutting leading in stops.
//!
//! Apply cuts the ground down to the road until the hill over it is
//! [`TUNNEL_COVER`] deep, and leaves it alone past that, so where the
//! cutting stops there's a step from the cutting's floor and sides up to
//! the hill's slope. A portal's face covers that step: a headwall round
//! the opening and wing walls out to where the cutting's sides meet the
//! hill. Every bore fits under [`TUNNEL_COVER`] of hill. Apply holes the
//! terrain's cells in each portal's mouth (`hole_mouths`), so the hill's
//! step doesn't close the opening, and the bore's floor runs a little out
//! past the portal over them.

use axcenity_core::{Color3, Material, SampleRect, TerrainData};
use axcenity_terrain::Placement;
use glam::{DVec2, DVec3, Vec2};

use super::shapes::{Frame, block, loft, mirrored, rect};
use super::{StructureSettings, TunnelKind, ground_beside, piece, put, top_of};
use crate::elevation::{LONGEST_SKIRT, SKIRT_RUN, TUNNEL_COVER};
use crate::paths::PathSettings;
use crate::roads::Piece;

/// Units between the road's span and the lining's wall: a walkway.
const WALKWAY: f64 = 1.8;
/// A walkway's top above the road's line.
const WALKWAY_TOP: f64 = 0.9;
/// A round-topped bore's walls' height before the vault starts, and the
/// most its vault rises above that (wider bores are flatter).
const SPRING: f64 = 7.0;
const MOST_RISE: f64 = 7.5;
/// A box's inside height.
const BOX_HEIGHT: f64 = 14.0;
/// The lining's thickness (about 50 cm), a box's roof's.
const LINING: f64 = 1.4;
const ROOF: f64 = 2.0;
/// How far under the road's line the floor slab reaches.
const FLOOR_BURY: f64 = 1.4;
/// Pieces of a vault's half circle.
const VAULT_PIECES: usize = 14;
/// A portal's thickness out in front of the bore and back into it, how
/// far it stands past the opening's top, and how far under the cutting.
const PORTAL_OUT: f64 = 1.2;
const PORTAL_IN: f64 = 1.8;
const PORTAL_ABOVE: f64 = 2.5;
const PORTAL_BURY: f64 = 1.5;
/// How far over the road the ground in front of a portal may climb
/// before Apply opens its cell (see [`hole_mouths`]).
const OPENING_CLEAR: f64 = 0.5;
/// How far the bore's floor runs out past each portal, over the cells
/// Apply holes in its mouth.
const APRON: f64 = 4.0;
/// A collar round the opening: how wide its ring is and how far it stands
/// out of the face.
const COLLAR_WIDE: f64 = 1.6;
const COLLAR_OUT: f64 = 0.7;
/// The coping along the headwall's top: how deep it is and how far it
/// overhangs the face each side.
const COPING_DEEP: f64 = 0.9;
const COPING_OUT: f64 = 0.5;
/// The headwall stands this far either side of the lining before the
/// wings start.
const HEADWALL_PAST: f64 = 2.0;
/// Units between lamps on each wall, and between real lights: one at
/// every lamp, taking turns from one wall to the other, each reaching
/// past the next two, so the walls are lit evenly all the way through.
const LAMP_SPACING: f64 = 9.0;
const LIGHT_SPACING: f64 = LAMP_SPACING;
/// How far (units) a tunnel's light reaches, and how bright it is:
/// brighter than a street's (1.5, 3,000 lm), as a road tunnel is lit far
/// brighter than the night outside, so a camera that adjusts to the lit
/// bore sees the night past its far mouth dark, not pale.
pub(super) const LIGHT_RANGE: f64 = 22.0;
pub(super) const LIGHT_BRIGHTNESS: f64 = 3.0;
pub(super) const LIGHT_LUMENS: f64 = 6_000.0;
/// The most lights one road's tunnels shine.
pub(super) const MOST_LIGHTS: usize = 160;
/// Units past the step a portal's wing reaches once the hill comes down
/// to the cutting.
const WING_PAST: f64 = 1.0;

const LINING_CONCRETE: Color3 = Color3::new(0.72, 0.71, 0.68);
const PORTAL_CONCRETE: Color3 = Color3::new(0.64, 0.63, 0.6);
const TRIM_CONCRETE: Color3 = Color3::new(0.74, 0.73, 0.7);
const WING_STONE: Color3 = Color3::new(0.5, 0.48, 0.45);
const WALKWAY_CONCRETE: Color3 = Color3::new(0.6, 0.6, 0.58);
const LAMP_GLOW: Color3 = Color3::new(1.0, 0.94, 0.82);
/// The colour a tunnel's lights shine.
pub(super) const LIGHT_COLOR: Color3 = Color3::new(1.0, 0.92, 0.8);

/// A bore's inside, across the road from its line: its half width, and
/// its roof's height `x` units from the middle.
struct Bore {
    kind: TunnelKind,
    half: f64,
    floor: f64,
}

impl Bore {
    fn of(path: &PathSettings, kind: TunnelKind) -> Bore {
        Bore {
            kind,
            half: f64::from(path.span()) + WALKWAY,
            floor: top_of(path) - 0.12,
        }
    }

    /// How high its vault rises over its walls.
    fn rise(&self) -> f64 {
        self.half.min(MOST_RISE)
    }

    /// The inside's top `x` units across from the middle (|x| at most
    /// `half`).
    fn roof(&self, x: f64) -> f64 {
        match self.kind {
            TunnelKind::Box => BOX_HEIGHT,
            TunnelKind::Mountain => {
                let u = (x / self.half).clamp(-1.0, 1.0);
                SPRING + self.rise() * (1.0 - u * u).max(0.0).sqrt()
            }
        }
    }

    /// The outside of its top.
    fn crown(&self) -> f64 {
        match self.kind {
            TunnelKind::Box => BOX_HEIGHT + ROOF,
            TunnelKind::Mountain => SPRING + self.rise() + LINING,
        }
    }

    /// The lining's sections: floor, walls and vault (or roof), each
    /// convex.
    fn lining(&self) -> Vec<Vec<DVec2>> {
        let (a, t) = (self.half, LINING);
        let mut out = vec![rect(-a - t, a + t, -FLOOR_BURY, self.floor)];
        let wall_top = match self.kind {
            TunnelKind::Box => BOX_HEIGHT,
            TunnelKind::Mountain => SPRING,
        };
        let wall = rect(a, a + t, self.floor - 0.5, wall_top);
        out.push(mirrored(&wall));
        out.push(wall);
        match self.kind {
            TunnelKind::Box => out.push(rect(-a - t, a + t, BOX_HEIGHT, BOX_HEIGHT + ROOF)),
            TunnelKind::Mountain => {
                let (b, bt) = (self.rise(), self.rise() + t);
                let at = |k: usize, r: f64, h: f64| {
                    let angle = std::f64::consts::PI * k as f64 / VAULT_PIECES as f64;
                    DVec2::new(r * angle.cos(), SPRING + h * angle.sin())
                };
                for k in 0..VAULT_PIECES {
                    out.push(vec![
                        at(k, a, b),
                        at(k, a + t, bt),
                        at(k + 1, a + t, bt),
                        at(k + 1, a, b),
                    ]);
                }
            }
        }
        out
    }
}

impl Bore {
    /// The collar's sections round the opening: a jamb each side and
    /// the ring over it (a lintel over a box), each convex.
    fn collar(&self) -> Vec<Vec<DVec2>> {
        let (a, w) = (self.half, COLLAR_WIDE);
        let jamb_top = match self.kind {
            TunnelKind::Box => BOX_HEIGHT,
            TunnelKind::Mountain => SPRING,
        };
        let jamb = rect(a, a + w, self.floor, jamb_top);
        let mut out = vec![mirrored(&jamb), jamb];
        match self.kind {
            TunnelKind::Box => out.push(rect(-a - w, a + w, BOX_HEIGHT, BOX_HEIGHT + w)),
            TunnelKind::Mountain => {
                let (b, bw) = (self.rise(), self.rise() + w);
                let at = |k: usize, r: f64, h: f64| {
                    let angle = std::f64::consts::PI * k as f64 / VAULT_PIECES as f64;
                    DVec2::new(r * angle.cos(), SPRING + h * angle.sin())
                };
                for k in 0..VAULT_PIECES {
                    out.push(vec![
                        at(k, a, b),
                        at(k, a + w, bw),
                        at(k + 1, a + w, bw),
                        at(k + 1, a, b),
                    ]);
                }
            }
        }
        out
    }
}

/// Lays the tunnel of `settings`' kind through the bore `run` (frames
/// along the road, in order), with a portal at each end, into `out`.
pub(super) fn tunnel(
    path: &PathSettings,
    settings: &StructureSettings,
    run: &[Frame],
    ground: &impl Fn(DVec2) -> Option<f64>,
    out: &mut Vec<Piece>,
) {
    if run.len() < 2 {
        return;
    }
    let bore = Bore::of(path, settings.tunnel);
    debug_assert!(bore.crown() < f64::from(TUNNEL_COVER));
    let lining = |body| piece("TunnelLining", body, Material::Concrete, LINING_CONCRETE);
    for section in bore.lining() {
        let sections = vec![section; run.len()];
        put(out, lining(loft(run, &sections, 0.0)));
    }
    // A walkway each side, where the road has no sidewalk of its own.
    if path.sidewalk <= 0.0 {
        let span = f64::from(path.span());
        let walk = rect(span, bore.half, bore.floor - 0.2, WALKWAY_TOP);
        // Out to the collar's face at each end.
        let past = PORTAL_OUT + COLLAR_OUT;
        let mut walk_run = run.to_vec();
        walk_run.insert(0, run[0].moved(-past));
        walk_run.push(run[run.len() - 1].moved(past));
        for section in [mirrored(&walk), walk] {
            let sections = vec![section; walk_run.len()];
            put(
                out,
                piece(
                    "TunnelWalkways",
                    loft(&walk_run, &sections, 0.0),
                    Material::Concrete,
                    WALKWAY_CONCRETE,
                ),
            );
        }
    }
    // The floor runs on out of each portal, over the mouth's holed cells.
    let floor = rect(
        -bore.half - LINING,
        bore.half + LINING,
        -FLOOR_BURY,
        bore.floor,
    );
    let (first, last) = (run[0], run[run.len() - 1]);
    for frames in [[first.moved(-APRON), first], [last, last.moved(APRON)]] {
        put(
            out,
            lining(loft(&frames, &[floor.clone(), floor.clone()], 0.0)),
        );
    }
    if settings.tunnel_lights {
        lamps(&bore, run, out);
    }
    portal(path, &bore, run[0], true, ground, out);
    portal(path, &bore, run[run.len() - 1], false, ground, out);
}

/// Where a lamp sits on each wall (X across, Y up), facing the road.
fn lamp_place(bore: &Bore) -> DVec2 {
    match bore.kind {
        TunnelKind::Box => DVec2::new(bore.half - 0.5, BOX_HEIGHT - 0.4),
        TunnelKind::Mountain => {
            let x = bore.half * 0.78;
            DVec2::new(x, bore.roof(x) - 0.4)
        }
    }
}

/// A row of glowing lamps along each wall, every [`LAMP_SPACING`].
fn lamps(bore: &Bore, run: &[Frame], out: &mut Vec<Piece>) {
    let place = lamp_place(bore);
    let (start, end) = (run[0].along, run[run.len() - 1].along);
    let mut along = start + LAMP_SPACING / 2.0;
    while along < end - 1.0 {
        let f = super::shapes::frame_at(run, along);
        for x in [place.x, -place.x] {
            let body = block(f.point(x, place.y), f.right, [0.3, 0.18, 1.2]);
            put(
                out,
                crate::roads::Piece {
                    collides: false,
                    shadow: false,
                    ..piece("TunnelLamps", body, Material::Neon, LAMP_GLOW)
                },
            );
        }
        along += LAMP_SPACING;
    }
}

/// Where the tunnel's real lights shine from along the bore `run`: every
/// [`LIGHT_SPACING`], taking turns from one wall to the other.
pub(super) fn lights(path: &PathSettings, kind: TunnelKind, run: &[Frame]) -> Vec<DVec3> {
    let bore = Bore::of(path, kind);
    let place = lamp_place(&bore);
    let (start, end) = (run[0].along, run[run.len() - 1].along);
    let mut out = Vec::new();
    let mut along = start + LIGHT_SPACING / 2.0;
    let mut side = 1.0;
    while along < end - 1.0 {
        let f = super::shapes::frame_at(run, along);
        out.push(f.point(place.x * side * 0.9, place.y - 0.8));
        side = -side;
        along += LIGHT_SPACING;
    }
    if out.is_empty() {
        let f = super::shapes::frame_at(run, (start + end) / 2.0);
        out.push(f.point(0.0, place.y - 0.8));
    }
    out
}

/// The portal at the bore's start (`at_start`, facing back along the
/// road) or end: columns of concrete across the cutting's end, from
/// under the cutting's floor and sides up to a level top over the
/// opening (with a coping along it) and to the hill behind past that,
/// with stone wing walls past the headwall over a Mountain bore, and a
/// collar standing out round the opening.
fn portal(
    path: &PathSettings,
    bore: &Bore,
    end: Frame,
    at_start: bool,
    ground: &impl Fn(DVec2) -> Option<f64>,
    out: &mut Vec<Piece>,
) {
    // Into the hill, from the portal's face.
    let inward = if at_start { 1.0 } else { -1.0 };
    let span = f64::from(path.span());
    let edge = f64::from(path.ground_offset(path.span()));
    // The cutting's floor and sides `x` across, above the line, as Apply
    // cuts them.
    let cutting = |x: f64| edge + (x.abs() - span).max(0.0) / f64::from(SKIRT_RUN);
    let hill =
        |x: f64| ground_beside(ground, &end, x, inward * (PORTAL_IN + 1.0)).map(|g| g - end.at.y);
    let solid = bore.half + LINING;
    let headwall = solid + HEADWALL_PAST;
    let least_top = bore.crown() + PORTAL_ABOVE;
    // How far out each side the face reaches: past the lining, and on
    // while the hill stands over the cutting's side.
    let reach = |sign: f64| {
        let mut x = headwall;
        while x < span + f64::from(LONGEST_SKIRT) {
            let next = x + 2.0;
            match hill(next * sign) {
                Some(h) if h > cutting(next) + 0.3 => x = next,
                _ => break,
            }
        }
        x + WING_PAST
    };
    let (right_reach, left_reach) = (reach(1.0), reach(-1.0));
    // Across the face: every unit over the headwall, every two past it,
    // with the opening's, the lining's and the headwall's edges exactly.
    let mut xs: Vec<f64> = Vec::new();
    let mut x = -left_reach;
    while x < right_reach {
        xs.push(x);
        x += if x.abs() < headwall { 1.0 } else { 2.0 };
    }
    xs.extend([
        right_reach,
        -bore.half,
        bore.half,
        -solid,
        solid,
        -headwall,
        headwall,
    ]);
    xs.sort_by(f64::total_cmp);
    xs.dedup_by(|a, b| (*a - *b).abs() < 0.05);
    let over = |x: f64| hill(x).map_or(least_top, |h| h + 0.6);
    // The headwall's top is level, as high as the hill over any of it.
    let level = xs
        .iter()
        .filter(|x| x.abs() <= headwall)
        .map(|&x| over(x))
        .fold(least_top, f64::max);
    let top_at = |x: f64| {
        if x.abs() <= headwall + 0.01 {
            level
        } else {
            over(x).max(cutting(x) + 0.5)
        }
    };
    // Frames from the face's front to its back.
    let span_of = |front: f64, back: f64| {
        if at_start {
            [end.moved(-front), end.moved(back)]
        } else {
            [end.moved(-back), end.moved(front)]
        }
    };
    let frames = span_of(PORTAL_OUT, PORTAL_IN);
    for pair in xs.windows(2) {
        let (a, b) = (pair[0], pair[1]);
        let middle = (a + b) / 2.0;
        // Over the opening the face starts at its roof; elsewhere under
        // the cutting.
        let bottom_at = |x: f64| {
            if middle.abs() < bore.half {
                bore.roof(x)
            } else {
                cutting(x) - PORTAL_BURY
            }
        };
        let (ta, tb) = (top_at(a), top_at(b));
        let (ba, bb) = (bottom_at(a), bottom_at(b));
        if ta <= ba + 0.05 && tb <= bb + 0.05 {
            continue;
        }
        let section = vec![
            DVec2::new(a, ba),
            DVec2::new(b, bb),
            DVec2::new(b, tb.max(bb + 0.05)),
            DVec2::new(a, ta.max(ba + 0.05)),
        ];
        let body = loft(&frames, &[section.clone(), section], 0.0);
        let wing = middle.abs() > headwall;
        let (name, material, color) = match (wing, bore.kind) {
            (true, TunnelKind::Mountain) => ("PortalWings", Material::Granite, WING_STONE),
            _ => ("TunnelPortals", Material::Concrete, PORTAL_CONCRETE),
        };
        put(out, piece(name, body, material, color));
    }
    // A coping along the headwall's level top, overhanging it front and
    // back, chamfered under its front edge.
    let coping = vec![
        DVec2::new(-headwall - COPING_OUT, level - COPING_DEEP),
        DVec2::new(headwall + COPING_OUT, level - COPING_DEEP),
        DVec2::new(headwall + COPING_OUT, level + 0.3),
        DVec2::new(-headwall - COPING_OUT, level + 0.3),
    ];
    let cap = span_of(PORTAL_OUT + COPING_OUT, PORTAL_IN + COPING_OUT);
    let trim = |body| piece("PortalTrim", body, Material::Concrete, TRIM_CONCRETE);
    put(out, trim(loft(&cap, &[coping.clone(), coping], 0.0)));
    // The collar stands out of the face round the opening.
    let ring = span_of(PORTAL_OUT + COLLAR_OUT, PORTAL_OUT - 0.1);
    for section in bore.collar() {
        put(out, trim(loft(&ring, &[section.clone(), section], 0.0)));
    }
}

/// Holes `data`'s cells (placed by `placement`) in the mouths of the
/// bore `run` of `path`: those by the portal, inside the lining's width,
/// where the ground comes lower than a tunnel's cover over the road, so
/// the step where the cutting stops doesn't close the opening. That step
/// can be a cell short of the bore's start, under the portal's face, so
/// cells out to the collar's front open too where they climb more than
/// [`OPENING_CLEAR`] over the road. Cells already holed stay so. Returns
/// how many it holed.
pub(super) fn hole_mouths(
    data: &mut TerrainData,
    placement: &Placement,
    path: &PathSettings,
    run: &[Frame],
) -> usize {
    let (size_x, size_z) = data.size();
    if run.len() < 2 || size_x < 2 || size_z < 2 {
        return 0;
    }
    let half = f64::from(path.span()) + WALKWAY + LINING;
    let step = f64::from(placement.cell_size(data).max_element());
    let mut cells = Vec::new();
    let mut rect: Option<SampleRect> = None;
    for (end, inward) in [(run[0], 1.0), (run[run.len() - 1], -1.0)] {
        let flat = |v: DVec3| DVec3::new(v.x, 0.0, v.z).normalize_or_zero();
        let (way, right) = (flat(end.way) * inward, flat(end.right));
        let reach = (half + PORTAL_IN + 2.0 * step) as f32;
        let (x, z) = (end.at.x as f32, end.at.z as f32);
        let low = placement.to_grid(data, x - reach, z - reach);
        let high = placement.to_grid(data, x + reach, z + reach);
        let clamp = |v: f32, size: usize| (v.max(0.0) as usize).min(size - 2);
        let (x0, x1) = (clamp(low.x.floor(), size_x), clamp(high.x.ceil(), size_x));
        let (z0, z1) = (clamp(low.y.floor(), size_z), clamp(high.y.ceil(), size_z));
        if low.x > (size_x - 1) as f32
            || low.y > (size_z - 1) as f32
            || high.x < 0.0
            || high.y < 0.0
        {
            continue;
        }
        let (x2, z2) = ((x1 + 2).min(size_x), (z1 + 2).min(size_z));
        rect = Some(rect.map_or(SampleRect::new(x0, z0, x2, z2), |r| {
            SampleRect::new(r.x0.min(x0), r.z0.min(z0), r.x1.max(x2), r.z1.max(z2))
        }));
        let below = end.at.y + f64::from(TUNNEL_COVER);
        for cz in z0..=z1 {
            for cx in x0..=x1 {
                let centre =
                    placement.to_world_xz(data, Vec2::new(cx as f32 + 0.5, cz as f32 + 0.5));
                let off = DVec3::new(
                    f64::from(centre.x) - end.at.x,
                    0.0,
                    f64::from(centre.y) - end.at.z,
                );
                let along = off.dot(way);
                if along < -(PORTAL_OUT + COLLAR_OUT + step)
                    || along > PORTAL_IN + step
                    || off.dot(right).abs() > half
                {
                    continue;
                }
                let corners = [(0, 0), (1, 0), (0, 1), (1, 1)].map(|(dx, dz)| {
                    f64::from(placement.world_y(data.heights()[(cz + dz) * size_x + cx + dx]))
                });
                let lowest = corners.into_iter().fold(f64::INFINITY, f64::min);
                let highest = corners.into_iter().fold(f64::NEG_INFINITY, f64::max);
                // A cell out in front of the portal only if it climbs to
                // where it would stand in the opening.
                let climbs = along >= -step / 2.0 || highest > end.at.y + OPENING_CLEAR;
                if lowest < below && climbs && !data.is_hole(cx, cz) {
                    cells.push(cz * size_x + cx);
                }
            }
        }
    }
    let Some(rect) = rect else {
        return 0;
    };
    if cells.is_empty() {
        return 0;
    }
    cells.sort_unstable();
    cells.dedup();
    let holes = data.holes_mut_in(rect);
    for &cell in &cells {
        holes[cell] = true;
    }
    cells.len()
}
