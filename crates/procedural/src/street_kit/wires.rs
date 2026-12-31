//! The lines strung between utility poles, each hanging in a catenary
//! (the curve a cable hangs in, [`axcenity_core::rope::rest_points`])
//! that sags by a share of its span, as real lines are strung: primaries
//! tight, the low lines a little looser. And a row of poles laid along a
//! line on the ground ([`lay`]): turned to bisect each bend, guyed where
//! the line ends or turns, some carrying a transformer.

use axcenity_core::{Color3, Material, Vector3};
use glam::{DVec2, DVec3};

use super::poles::{self, PoleKind};
use super::shapes::{Place, tube};
use super::{Part, m, put};
use crate::rng::Rng;

/// Bare aluminium line, weathered dull.
pub const BARE: Color3 = Color3::new(0.42, 0.43, 0.44);
/// A phone or cable line's black jacket.
const JACKET: Color3 = Color3::new(0.05, 0.05, 0.05);

/// What a line carries, which says how thick it is, what it looks like
/// and how much it sags.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Wire {
    Primary = 0,
    Neutral = 1,
    Secondary = 2,
    Telecom = 3,
}

impl Wire {
    pub fn name(self) -> &'static str {
        match self {
            Wire::Primary => "Primary",
            Wire::Neutral => "Neutral",
            Wire::Secondary => "Secondary",
            Wire::Telecom => "Telecom",
        }
    }

    /// The line a pole's point is for, by the point's name in
    /// [`super::Fixture::points`] (`Primary1`, `Neutral`, `Secondary2`,
    /// `Telecom1`…). `None` for a name that's no line's.
    pub fn of_point(name: &str) -> Option<Wire> {
        [Wire::Primary, Wire::Neutral, Wire::Secondary, Wire::Telecom]
            .into_iter()
            .find(|wire| {
                name.strip_prefix(wire.name())
                    .is_some_and(|rest| rest.chars().all(|c| c.is_ascii_digit()))
            })
    }

    /// Its radius in units: a bare conductor's 16 mm across, a phone
    /// cable's 40 mm. Far away the renderer keeps it a pixel wide and fades
    /// it ([`radius_of`]), so it needn't be drawn fatter than it is.
    pub fn radius(self) -> f64 {
        match self {
            Wire::Telecom => TELECOM_RADIUS,
            _ => LINE_RADIUS,
        }
    }

    /// How far its middle hangs below the straight line, as a share of
    /// its span.
    pub fn sag(self) -> f64 {
        match self {
            Wire::Primary => 0.018,
            Wire::Neutral => 0.02,
            Wire::Secondary => 0.026,
            Wire::Telecom => 0.016,
        }
    }

    fn look(self) -> (&'static str, Material, Color3) {
        match self {
            Wire::Telecom => ("UtilityCables", Material::Rubber, JACKET),
            _ => ("UtilityLines", Material::Metal, BARE),
        }
    }
}

/// A bare line's radius (primaries, neutral, secondaries and the
/// transformer's leads): every tube of `UtilityLines` is this thick.
pub const LINE_RADIUS: f64 = m(0.008);
/// A phone cable's (`UtilityCables`).
pub const TELECOM_RADIUS: f64 = m(0.02);
/// A guy strand's (`UtilityGuys`; its anchor rod is thicker).
pub const GUY_RADIUS: f64 = m(0.006);

/// The radius of the wires a kit part of this name is made of, for the
/// renderer's far wires (`ModelMaterial::wire_radius`), or 0 for a part
/// that isn't wires. A part's tubes may be thicker than it (it only
/// spreads a tube too thin to see), never thinner.
pub fn radius_of(name: &str) -> f32 {
    (match name {
        "UtilityLines" => LINE_RADIUS,
        "UtilityCables" => TELECOM_RADIUS,
        "UtilityGuys" => GUY_RADIUS,
        // A car ferry's welded seams, its masts' stays and its whip
        // antennas (`ferry::ferry_details`).
        "FerryWhiteSeams" | "FerryHullSeams" => m(crate::ferry::SEAM),
        "FerryStays" => m(crate::ferry::STAY),
        "FerryWhips" => m(crate::ferry::WHIP),
        // A train's thin lines: fan guards, sheet seams, pipes and cables.
        "CarFanGuards" => m(0.008),
        "CarRoofSeams" | "CarKitSeams" | "CarCabSeams" => m(0.006),
        "CarPipes" => m(0.012),
        "CarUnderPipes" => m(0.02),
        "CarHandles" => m(0.01),
        _ => 0.0,
    }) as f32
}

/// The length of a line between two points `chord` apart that sags
/// `sag` units at its middle (a parabola's, close enough for a taut
/// line: c + 8s²/3c).
pub fn length_for_sag(chord: f64, sag: f64) -> f64 {
    if chord <= 1e-9 {
        return sag.max(0.0) * 2.0;
    }
    chord + 8.0 * sag * sag / (3.0 * chord)
}

/// The points of a line hanging from `a` to `b`, sagging `share` of its
/// span (seen from above) at its middle.
pub fn span_points(a: DVec3, b: DVec3, share: f64) -> Vec<DVec3> {
    let flat = DVec2::new(b.x - a.x, b.z - a.z).length();
    let chord = a.distance(b);
    let length = length_for_sag(chord, share * flat);
    let count = ((flat / m(2.5)).ceil() as usize).clamp(6, 24) + 1;
    let v = |p: DVec3| Vector3::new(p.x as f32, p.y as f32, p.z as f32);
    axcenity_core::rope::rest_points(v(a), Some(v(b)), length as f32, count)
        .into_iter()
        .map(|p| DVec3::new(f64::from(p.x), f64::from(p.y), f64::from(p.z)))
        .collect()
}

/// The line `wire` from `a` to `b`, added to `parts`.
pub fn string(wire: Wire, a: DVec3, b: DVec3, parts: &mut Vec<Part>) {
    let (name, material, color) = wire.look();
    let points = span_points(a, b, wire.sag());
    put(
        parts,
        Part::new(name, tube(&points, wire.radius(), 5), material, color),
    );
}

/// The lines between two poles' points (the same points of the same
/// kind of pole, in order).
pub fn string_between(from: &[poles::WirePoint], to: &[poles::WirePoint], parts: &mut Vec<Part>) {
    for (a, b) in from.iter().zip(to) {
        string(a.wire, a.at, b.at, parts);
    }
}

/// Turns sharper than this (degrees) get a guy wire.
pub(crate) const GUY_TURN: f64 = 12.0;
/// A guy's anchor is this share of its height out from the pole.
pub(crate) const GUY_LEAD: f64 = 0.45;

/// A row of poles of `kind` standing at `feet` (world points on the
/// ground, in order), strung with their lines from first to last, `out`
/// being the way from the line toward the road at each foot (the side
/// the transformer hangs). Guyed at both ends and where the row turns
/// more than [`GUY_TURN`], each guy's anchor standing on `ground` (world
/// X, Z to its height, `None` off the ground: level with the foot).
/// `seed` picks which poles carry a transformer (about one in four,
/// never at an end). The parts, in the world.
pub fn lay(
    kind: PoleKind,
    feet: &[DVec3],
    toward_road: &[DVec3],
    seed: u64,
    ground: &impl Fn(DVec2) -> Option<f64>,
) -> Vec<Part> {
    let mut parts = Vec::new();
    let n = feet.len();
    if n == 0 {
        return parts;
    }
    let plain = poles::pole(kind, false);
    let with_transformer = poles::pole(kind, true);
    let mut last_points: Option<Vec<poles::WirePoint>> = None;
    for i in 0..n {
        let foot = feet[i];
        // The way the line runs here: from the pole before to the one
        // after, so the crossarm bisects a bend.
        let before = feet[i.saturating_sub(1)];
        let after = feet[(i + 1).min(n - 1)];
        let way = DVec3::new(after.x - before.x, 0.0, after.z - before.z)
            .try_normalize()
            .unwrap_or(DVec3::Z);
        // The pole's own X (the arm) across the line, its -X toward the
        // road; its +Z then runs back along the line.
        let across = DVec3::new(-way.z, 0.0, way.x);
        let road = toward_road.get(i).copied().unwrap_or(-across);
        let x = if across.dot(road) > 0.0 {
            -across
        } else {
            across
        };
        let place = Place::upright(foot, x);
        let transformer = i > 0 && i + 1 < n && Rng::new(seed, i as u64).unit() < 0.25;
        let pole = if transformer {
            &with_transformer
        } else {
            &plain
        };
        let (pole_parts, points) = poles::placed(pole, &place);
        for part in pole_parts {
            put(&mut parts, part);
        }
        if let Some(previous) = &last_points {
            string_between(previous, &points, &mut parts);
        }
        last_points = Some(points);
        // Guy wires: pulled the other way from the lines' pull.
        let mut pull = DVec3::ZERO;
        if i > 0 {
            pull += (feet[i - 1] - foot).with_y(0.0).normalize_or_zero();
        }
        if i + 1 < n {
            pull += (feet[i + 1] - foot).with_y(0.0).normalize_or_zero();
        }
        let ends = n > 1 && (i == 0 || i + 1 == n);
        let turn = if i > 0 && i + 1 < n {
            let a = (foot - feet[i - 1]).with_y(0.0).normalize_or_zero();
            let b = (feet[i + 1] - foot).with_y(0.0).normalize_or_zero();
            a.dot(b).clamp(-1.0, 1.0).acos().to_degrees()
        } else {
            0.0
        };
        if (ends || turn > GUY_TURN) && pull.length_squared() > 1e-9 {
            let attach = place.point(pole.guy);
            let away = -pull.normalize();
            let lead = (attach.y - foot.y) * GUY_LEAD;
            let at = foot + away * lead;
            let y = ground(DVec2::new(at.x, at.z)).unwrap_or(foot.y);
            poles::guy_parts(attach, DVec3::new(at.x, y, at.z), &mut parts);
        }
    }
    parts
}
