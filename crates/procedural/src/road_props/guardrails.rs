//! Steel guardrails to real sizes: an AASHTO M180 W-beam (310 mm tall,
//! two crests) or thrie-beam (508 mm, three crests) at its real mounting
//! height, held off W6×9 steel posts 1.905 m apart by composite blockouts,
//! bolted through at each post and spliced every 3.81 m, where one rail
//! panel laps over the next with eight (or twelve) button-head bolts.
//!
//! Each run ends one of two ways ([`Ends`]): turned down, curving into the
//! ground and flaring away from the road as a buried-in-backslope end
//! does, or in an energy-absorbing extruder head, a steel chute on the
//! rail's end with a flat impact plate in yellow and black chevrons.
//!
//! Distances are in units (0.35 m); [`MM`] turns millimetres into them.

use axcenity_core::{Color3, Material};
use axcenity_mesh_edit::profile::{self, Body, Sweep};
use glam::{DVec2, DVec3};

use super::{BURY, add, cuboid, piece, point_at, put, right_of};
use crate::roads::{Piece, cut, flat};

/// Units in a millimetre.
pub(crate) const MM: f64 = 1.0 / 350.0;

/// Galvanized steel, the rail's and the posts' (the posts a little darker,
/// as they weather), and the blockouts' recycled composite.
const GALVANIZED: Color3 = Color3::new(0.66, 0.68, 0.69);
const POST_STEEL: Color3 = Color3::new(0.55, 0.57, 0.58);
const COMPOSITE: Color3 = Color3::new(0.16, 0.16, 0.17);
const CHEVRON_YELLOW: Color3 = Color3::new(0.98, 0.8, 0.05);
const CHEVRON_BLACK: Color3 = Color3::new(0.05, 0.05, 0.05);

/// How far apart posts stand: 1.905 m (6 ft 3 in) on centre.
const POST_SPACING: f64 = 1905.0 * MM;
/// A rail panel's length between splices: 3.81 m (12 ft 6 in).
const PANEL: f64 = 3810.0 * MM;
/// How far a splice's two panels overlap.
const LAP: f64 = 318.0 * MM;
/// The steel's thickness, drawn a little thicker than its 2.67 mm (12
/// gauge) so it reads from afar.
const STEEL: f64 = 6.0 * MM;
/// How deep a rail's corrugation is, front of a crest to back of a valley.
const DEPTH: f64 = 83.0 * MM;
/// The short lip folded back along a rail's top and bottom edges.
const LIP: f64 = 20.0 * MM;
/// A W6×9 post: its depth across the road, its flanges' width along it,
/// and the flange and web thickness (drawn thicker, as the rail is).
const POST_DEPTH: f64 = 152.0 * MM;
const POST_WIDTH: f64 = 100.0 * MM;
const FLANGE: f64 = 9.0 * MM;
const WEB: f64 = 7.0 * MM;
/// A blockout: across the road (holding the rail off the post, so a tire
/// doesn't snag on the post) and along it.
const BLOCK_DEPTH: f64 = 200.0 * MM;
const BLOCK_WIDTH: f64 = 150.0 * MM;
/// A button-head bolt's head: radius and how far it stands proud.
const BOLT: f64 = 16.0 * MM;
const BOLT_PROUD: f64 = 8.0 * MM;
/// A splice's two columns of bolts, either side of where the panels meet.
const SPLICE_COLUMNS: f64 = 50.0 * MM;
/// Units over which a turned-down end comes down into the ground, and how
/// far it flares away from the road as it does.
const TURN_DOWN: f64 = 10.0;
const FLARE: f64 = 1.2;
/// An extruder head: its chute's length along the rail, and its impact
/// plate's size across and up, and thickness.
const CHUTE: f64 = 1350.0 * MM;
const PLATE_ACROSS: f64 = 380.0 * MM;
const PLATE_UP: f64 = 640.0 * MM;
const PLATE: f64 = 25.0 * MM;
/// Chevron stripes across an impact plate.
const STRIPES: usize = 5;

/// Which beam a guardrail is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Rail {
    /// AASHTO M180 W-beam: 310 mm, two crests, its top 787 mm (31 in) up.
    WBeam,
    /// Thrie-beam: 508 mm, three crests, its top 864 mm (34 in) up, for
    /// heavier vehicles and bridge approaches.
    ThrieBeam,
}

impl Rail {
    /// Its height, foot of the rail to its top.
    pub(crate) fn height(self) -> f64 {
        match self {
            Rail::WBeam => 310.0 * MM,
            Rail::ThrieBeam => 508.0 * MM,
        }
    }

    /// How high its foot stands over the ground it's on.
    pub(crate) fn bottom(self) -> f64 {
        match self {
            Rail::WBeam => 477.0 * MM,
            Rail::ThrieBeam => 356.0 * MM,
        }
    }

    fn crests(self) -> usize {
        match self {
            Rail::WBeam => 2,
            Rail::ThrieBeam => 3,
        }
    }

    /// Heights (over the rail's foot) of its valleys, where a post's bolt
    /// goes through.
    fn valleys(self) -> Vec<f64> {
        let n = self.crests();
        (1..n)
            .map(|k| self.height() * k as f64 / n as f64)
            .collect()
    }

    /// Heights of a splice's rows of bolts: on the slopes either side of
    /// each crest.
    fn splice_rows(self) -> Vec<f64> {
        let n = self.crests() as f64;
        (0..self.crests())
            .flat_map(|k| {
                let crest = (k as f64 + 0.5) / n;
                [crest - 0.27 / n, crest + 0.27 / n]
            })
            .map(|t| t * self.height())
            .collect()
    }

    /// How tall a blockout is: the rail's height less a little, so it
    /// hides behind the rail.
    fn block_height(self) -> f64 {
        self.height() - 20.0 * MM
    }

    /// How far a point on the rail's road-facing side, `y` over its foot,
    /// stands back from its crests: 0 on a crest, [`DEPTH`] in a valley
    /// and at its edges.
    fn set_back(self, y: f64) -> f64 {
        let t = (y / self.height()).clamp(0.0, 1.0);
        let wave = (std::f64::consts::TAU * self.crests() as f64 * t).cos();
        DEPTH * (0.5 + 0.5 * wave)
    }
}

/// How a guardrail's runs end.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Ends {
    /// Turned down into the ground, flaring away from the road.
    #[default]
    TurnedDown,
    /// An energy-absorbing extruder head with a chevron impact plate.
    ExtruderHead,
}

/// Units a guardrail takes up across, from the front of its crests to the
/// back of its posts.
pub(crate) fn depth() -> f64 {
    DEPTH + LIP + BLOCK_DEPTH + POST_DEPTH
}

/// `rail` across, X out from its crests' front at `face` and Y up from
/// its foot `foot`: its corrugated road-facing side, a lip folded back
/// at its top and bottom, then the same shape again [`STEEL`] behind.
pub(crate) fn rail_profile(rail: Rail, face: f64, foot: f64) -> Vec<DVec2> {
    let steps = 10 * rail.crests();
    let front: Vec<DVec2> = (0..=steps)
        .map(|k| {
            let y = rail.height() * k as f64 / steps as f64;
            DVec2::new(face + rail.set_back(y), foot + y)
        })
        .collect();
    let mut outline = vec![DVec2::new(face + DEPTH + LIP, foot)];
    outline.extend(front.iter().copied());
    outline.push(DVec2::new(face + DEPTH + LIP, foot + rail.height()));
    outline.push(DVec2::new(face + DEPTH + LIP, foot + rail.height() - STEEL));
    outline.extend(front.iter().rev().map(|p| {
        let y = (p.y - foot).clamp(STEEL, rail.height() - STEEL);
        DVec2::new(face + rail.set_back(y) + STEEL, foot + y)
    }));
    outline.push(DVec2::new(face + DEPTH + LIP, foot + STEEL));
    outline
}

/// One run of guardrail, `a` to `b` along `open` (unless `closed`, the
/// whole ring): the rail at its mounting height over `foot`, its crests'
/// front `face` units out on `side`'s side, ended as `ends` says.
#[allow(clippy::too_many_arguments)]
pub(crate) fn run(
    rail: Rail,
    ends: Ends,
    open: &[DVec3],
    (a, b): (f64, f64),
    closed: bool,
    face: f64,
    foot: f64,
    flip: bool,
    out: &mut Vec<Piece>,
) -> Result<(), String> {
    let sign = if flip { -1.0 } else { 1.0 };
    let turned = !closed && ends == Ends::TurnedDown;
    let headed = !closed && ends == Ends::ExtruderHead;
    // How far the rail comes down, and flares away from the road, `along`
    // the line: only near a turned-down end.
    let bend = |along: f64| -> (f64, f64) {
        if !turned {
            return (0.0, 0.0);
        }
        let from_end = (along - a).min(b - along);
        let t = (from_end / TURN_DOWN).clamp(0.0, 1.0);
        let s = 1.0 - t * t * (3.0 - 2.0 * t);
        ((rail.bottom() + rail.height() + 0.5) * s, FLARE * s)
    };
    // The point on the line `along` it, moved as the rail is there, and
    // the way out from the road.
    let frame = |along: f64| -> (DVec3, DVec3) {
        let (p, way) = point_at(open, along);
        let right = right_of(way) * sign;
        let (down, flare) = bend(along);
        (p + right * flare - DVec3::Y * down, right)
    };
    let bent = |from: f64, to: f64| -> Vec<DVec3> {
        let mut line = if closed && from <= a && to >= b {
            open[..open.len() - 1].to_vec()
        } else {
            cut(open, from, to)
        };
        let mut walked = from;
        for i in 0..line.len() {
            if i > 0 {
                walked += flat(line[i - 1], line[i]);
            }
            line[i] = frame(walked).0;
        }
        line
    };
    let how = |closed| Sweep {
        closed,
        flip,
        tile: 8.0,
        ..Sweep::default()
    };
    let rail_foot = foot + rail.bottom();
    // An extruder head's chute takes the rail's last stretch at each end.
    let (from, to) = if headed {
        (a + PLATE, b - PLATE)
    } else {
        (a, b)
    };
    let beam = rail_profile(rail, face, rail_foot);
    let body = profile::sweep(&beam, &bent(from, to), &how(closed))?;
    put(
        out,
        piece("Guardrails", body, Material::Metal, GALVANIZED, true),
    );

    // Splices: the next panel lapped over this one, and its bolts.
    let mut hardware = Body::default();
    let lapped = rail_profile(rail, face - STEEL, rail_foot);
    let mut splice = from + PANEL;
    while splice + LAP < to {
        let lap = bent(splice - LAP / 2.0, splice + LAP / 2.0);
        if lap.len() >= 2 {
            add(&mut hardware, profile::sweep(&lapped, &lap, &how(false))?);
        }
        for column in [-SPLICE_COLUMNS, SPLICE_COLUMNS] {
            let (p, right) = frame(splice + column);
            for &y in &rail.splice_rows() {
                let x = face - STEEL + rail.set_back(y);
                add(
                    &mut hardware,
                    bolt_head(p + right * x + DVec3::Y * (rail_foot + y), -right),
                );
            }
        }
        splice += PANEL;
    }

    // Posts, each with a blockout and the bolt through the rail into it.
    let mut posts = Body::default();
    let mut blocks = Body::default();
    let (first, last) = if closed {
        (0.0, b)
    } else if turned {
        (a + TURN_DOWN * 0.3, b - TURN_DOWN * 0.3)
    } else {
        (a + CHUTE + 0.5, b - CHUTE - 0.5)
    };
    let span = (last - first).max(0.0);
    let gaps = (span / POST_SPACING).round().max(1.0);
    let step = span / gaps;
    for k in 0..=gaps as usize {
        let at = first + step * k as f64;
        if closed && k == gaps as usize {
            break;
        }
        // In a turned-down end the rail tilts as it comes down: a shorter
        // post hides behind it with no blockout, while it stands clear of
        // the ground.
        let down = bend(at).0;
        let bending = down > 0.05;
        if rail.bottom() - down < 0.3 {
            continue;
        }
        let (p, right) = frame(at);
        let along = right.cross(DVec3::Y).normalize_or_zero();
        let axes = [right, DVec3::Y, along];
        let block_x = face + DEPTH + LIP;
        let post_x = block_x + BLOCK_DEPTH;
        let mid = rail_foot + rail.height() / 2.0;
        let top = if bending {
            rail_foot + rail.height() * 0.35
        } else {
            rail_foot + rail.height() - 30.0 * MM
        };
        let bottom = foot - BURY - (p.y - point_at(open, at).0.y).min(0.0);
        let half_up = (top - bottom) / 2.0;
        let middle = (top + bottom) / 2.0;
        // An I-section: two flanges along the road and the web across.
        for x in [post_x + FLANGE / 2.0, post_x + POST_DEPTH - FLANGE / 2.0] {
            add(
                &mut posts,
                cuboid(
                    p + right * x + DVec3::Y * middle,
                    axes,
                    [FLANGE / 2.0, half_up, POST_WIDTH / 2.0],
                ),
            );
        }
        add(
            &mut posts,
            cuboid(
                p + right * (post_x + POST_DEPTH / 2.0) + DVec3::Y * middle,
                axes,
                [POST_DEPTH / 2.0 - FLANGE, half_up, WEB / 2.0],
            ),
        );
        if bending {
            continue;
        }
        add(
            &mut blocks,
            cuboid(
                p + right * (block_x + BLOCK_DEPTH / 2.0) + DVec3::Y * mid,
                axes,
                [
                    BLOCK_DEPTH / 2.0,
                    rail.block_height() / 2.0,
                    BLOCK_WIDTH / 2.0,
                ],
            ),
        );
        for y in rail.valleys() {
            let x = face + rail.set_back(y);
            add(
                &mut hardware,
                bolt_head(p + right * x + DVec3::Y * (rail_foot + y), -right),
            );
        }
    }
    put(
        out,
        piece("GuardrailPosts", posts, Material::Metal, POST_STEEL, true),
    );
    put(
        out,
        piece(
            "GuardrailBlockouts",
            blocks,
            Material::Plastic,
            COMPOSITE,
            true,
        ),
    );
    put(
        out,
        piece(
            "GuardrailBolts",
            hardware,
            Material::Metal,
            GALVANIZED,
            false,
        ),
    );

    if headed {
        for (end, inward) in [(a, 1.0), (b, -1.0)] {
            extruder_head(rail, open, end, inward, face, rail_foot, sign, out);
        }
    }
    Ok(())
}

/// A button-head bolt's head on the rail at `at`, facing `out` (towards
/// the road): a low six-sided dome.
fn bolt_head(at: DVec3, out: DVec3) -> Body {
    let mut body = Body::default();
    let side = if out.y.abs() < 0.9 {
        DVec3::Y
    } else {
        DVec3::X
    };
    let u = out.cross(side).normalize_or_zero();
    let v = out.cross(u).normalize_or_zero();
    let ring = |radius: f64, lift: f64| -> Vec<DVec3> {
        (0..6)
            .map(|k| {
                let angle = std::f64::consts::TAU * k as f64 / 6.0;
                at + out * lift + (u * angle.cos() + v * angle.sin()) * radius
            })
            .collect()
    };
    let (base, top) = (ring(BOLT, 0.0), ring(BOLT * 0.55, BOLT_PROUD));
    let mut push = |p: DVec3, n: DVec3| {
        body.positions.push([p.x as f32, p.y as f32, p.z as f32]);
        body.normals.push([n.x as f32, n.y as f32, n.z as f32]);
        body.uvs.push([0.0, 0.0]);
        body.positions.len() as u32 - 1
    };
    for k in 0..6 {
        let j = (k + 1) % 6;
        let normal = (top[k] - base[k])
            .cross(base[j] - base[k])
            .normalize_or_zero();
        let normal = if normal.dot(out) < 0.0 {
            -normal
        } else {
            normal
        };
        let i = [
            push(base[k], normal),
            push(base[j], normal),
            push(top[j], normal),
            push(top[k], normal),
        ];
        let (first, second) = if (base[j] - base[k]).cross(top[k] - base[k]).dot(normal) > 0.0 {
            ([i[0], i[1], i[3]], [i[1], i[2], i[3]])
        } else {
            ([i[0], i[3], i[1]], [i[1], i[3], i[2]])
        };
        body.indices.extend(first);
        body.indices.extend(second);
    }
    let centre = push(at + out * BOLT_PROUD, out);
    let cap: Vec<u32> = top.iter().map(|&p| push(p, out)).collect();
    for k in 0..6 {
        let j = (k + 1) % 6;
        let tri = if (top[k] - at).cross(top[j] - at).dot(out) > 0.0 {
            [centre, cap[k], cap[j]]
        } else {
            [centre, cap[j], cap[k]]
        };
        body.indices.extend(tri);
    }
    body
}

/// An extruder head at the end of a run `end` along `open`, the rail
/// running `inward` (+1 along the line, -1 back) from it: a steel chute
/// over the rail's last [`CHUTE`], and at its nose a flat impact plate
/// facing oncoming traffic, striped in yellow and black chevrons.
#[allow(clippy::too_many_arguments)]
fn extruder_head(
    rail: Rail,
    open: &[DVec3],
    end: f64,
    inward: f64,
    face: f64,
    rail_foot: f64,
    sign: f64,
    out: &mut Vec<Piece>,
) {
    let (p, way) = point_at(open, end + inward * CHUTE / 2.0);
    let right = right_of(way) * sign;
    let along = right.cross(DVec3::Y).normalize_or_zero();
    let axes = [right, DVec3::Y, along];
    let middle_x = face + DEPTH / 2.0;
    let middle_y = rail_foot + rail.height() / 2.0;
    let mut steel = Body::default();
    // The chute: a box round the rail, a little bigger than it.
    add(
        &mut steel,
        cuboid(
            p + right * middle_x + DVec3::Y * middle_y,
            axes,
            [
                DEPTH / 2.0 + 60.0 * MM,
                rail.height() / 2.0 + 50.0 * MM,
                CHUTE / 2.0,
            ],
        ),
    );
    // The impact plate across the chute's nose.
    let (nose, _) = point_at(open, end);
    let plate_mid = nose + right * middle_x + DVec3::Y * (middle_y - 40.0 * MM);
    add(
        &mut steel,
        cuboid(
            plate_mid,
            axes,
            [PLATE_ACROSS / 2.0, PLATE_UP / 2.0, PLATE / 2.0],
        ),
    );
    put(
        out,
        piece(
            "GuardrailTerminals",
            steel,
            Material::Metal,
            GALVANIZED,
            true,
        ),
    );
    // Chevrons on the plate's front, sloping down towards the road.
    // `along` is back down the line (on `sign`'s side): the plate faces
    // away from the rail.
    let facing = along * inward * sign;
    let front = plate_mid + facing * (PLATE / 2.0 + 1.5 * MM);
    let corner =
        |u: f64, v: f64| front + right * (u * PLATE_ACROSS / 2.0) + DVec3::Y * (v * PLATE_UP / 2.0);
    let mut colours = [Body::default(), Body::default()];
    for k in 0..STRIPES * 2 {
        // Bands of u + v, each its share of -2..2, clipped to the plate.
        let low = -2.0 + 4.0 * k as f64 / (STRIPES * 2) as f64;
        let high = -2.0 + 4.0 * (k + 1) as f64 / (STRIPES * 2) as f64;
        let square = [
            DVec2::new(-1.0, -1.0),
            DVec2::new(1.0, -1.0),
            DVec2::new(1.0, 1.0),
            DVec2::new(-1.0, 1.0),
        ];
        let band = clip(&clip(&square, 1.0, low), -1.0, -high);
        if band.len() < 3 {
            continue;
        }
        let points: Vec<DVec3> = band.iter().map(|q| corner(q.x, q.y)).collect();
        flat_polygon(&mut colours[k % 2], &points, facing);
    }
    let [yellow, black] = colours;
    put(
        out,
        piece(
            "GuardrailChevrons",
            yellow,
            Material::SmoothPlastic,
            CHEVRON_YELLOW,
            false,
        ),
    );
    put(
        out,
        piece(
            "GuardrailChevronsDark",
            black,
            Material::SmoothPlastic,
            CHEVRON_BLACK,
            false,
        ),
    );
}

/// `polygon` (convex) with what has `sign × (x + y)` under `limit` cut
/// away.
fn clip(polygon: &[DVec2], sign: f64, limit: f64) -> Vec<DVec2> {
    let inside = |p: DVec2| sign * (p.x + p.y) >= limit;
    let mut out = Vec::new();
    for k in 0..polygon.len() {
        let (p, q) = (polygon[k], polygon[(k + 1) % polygon.len()]);
        if inside(p) {
            out.push(p);
        }
        if inside(p) != inside(q) {
            let (fp, fq) = (sign * (p.x + p.y) - limit, sign * (q.x + q.y) - limit);
            out.push(p.lerp(q, fp / (fp - fq)));
        }
    }
    out
}

/// A flat convex polygon of `points` facing `normal`, as a fan.
fn flat_polygon(body: &mut Body, points: &[DVec3], normal: DVec3) {
    let base = body.positions.len() as u32;
    for p in points {
        body.positions.push([p.x as f32, p.y as f32, p.z as f32]);
        body.normals
            .push([normal.x as f32, normal.y as f32, normal.z as f32]);
        body.uvs.push([0.0, 0.0]);
    }
    let turning = (points[1] - points[0])
        .cross(points[2] - points[0])
        .dot(normal);
    for k in 1..points.len() as u32 - 1 {
        if turning > 0.0 {
            body.indices.extend([base, base + k, base + k + 1]);
        } else {
            body.indices.extend([base, base + k + 1, base + k]);
        }
    }
}
