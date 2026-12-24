//! Steel guardrails to real sizes: an AASHTO M180 W-beam (310 mm tall,
//! two crests) or thrie-beam (508 mm, three crests) at its real mounting
//! height, held off W6×9 steel posts 1.905 m apart by steel blockouts cut
//! from the same section, bolted through at each post and spliced every
//! 3.81 m, where one rail panel laps over the next with eight (or twelve)
//! button-head bolts. All of it galvanized ([`steel::GALVANIZED_MATERIAL`]),
//! the posts and bolts weathered, rusting where they leave the ground.
//!
//! Each run ends one of three ways ([`Ends`]): turned down, curving into a
//! patch of bare soil and flaring away from the road as a
//! buried-in-backslope end does; in an energy-absorbing extruder head (a
//! tapered steel housing on the rail's end, a rimmed impact face striped in
//! yellow and black, a marker on the rail behind it, and a post with a
//! ground strut and an anchor cable under it); or in a rounded end shoe,
//! the rail's end curled back away from the road.
//!
//! Distances are in units (0.35 m); [`MM`] turns millimetres into them.

use axcenity_core::{Color3, Material};
use axcenity_mesh_edit::profile::{self, Body, Sweep};
use glam::{DVec2, DVec3};

use super::steel::{
    GALVANIZED_MATERIAL, MM, WEATHERED_MATERIAL, bar, bolt_head, i_section, stripes,
};
use super::{BURY, add, piece, point_at, put, right_of};
use crate::roads::{Piece, cut, flat};

/// Tints over the galvanized maps: the rail's, the posts' (a little
/// darker, as they weather), the terminals'; the soil a turned-down end
/// is buried in; and a marker's chevrons (matte, as sheeting is: gloss
/// would mirror the sky at a glance).
const RAIL_TINT: Color3 = Color3::new(0.92, 0.93, 0.94);
const POST_TINT: Color3 = Color3::new(0.84, 0.85, 0.86);
const HEAD_TINT: Color3 = Color3::new(0.88, 0.89, 0.9);
const SOIL: Color3 = Color3::new(0.4, 0.32, 0.23);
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
/// How far a post's top stands over the rail's, so its I shows.
const POST_PROUD: f64 = 40.0 * MM;
/// A blockout's depth across the road (holding the rail off the post, so
/// a tire doesn't snag on the post), and how much taller than the rail it
/// is.
const BLOCK_DEPTH: f64 = 200.0 * MM;
const BLOCK_PROUD: f64 = 46.0 * MM;
/// A button-head bolt's head: radius and how far it stands proud.
const BOLT: f64 = 16.0 * MM;
const BOLT_PROUD: f64 = 8.0 * MM;
/// Where on the weathered map a bolt takes its shade: just above the
/// ground's rust line, so some bolts show a little rust and most don't.
const BOLT_SHADE: f64 = 1.0 - 70.0 * MM / 8.0;
/// A splice's two columns of bolts, either side of where the panels meet.
const SPLICE_COLUMNS: f64 = 50.0 * MM;
/// Units over which a turned-down end comes down into the ground, how far
/// it flares away from the road as it does, and how deep its tip goes
/// under the ground.
const TURN_DOWN: f64 = 10.0;
const FLARE: f64 = 1.2;
const TIP_BURY: f64 = 0.6;
/// The bare soil a turned-down end goes into: half its length along the
/// rail and across it, and how high it heaps in the middle.
const SOIL_ALONG: f64 = 1.6;
const SOIL_ACROSS: f64 = 1.1;
const SOIL_HEAP: f64 = 0.14;
/// An extruder head: its whole length along the rail; its impact head's
/// length, size across and up; the rim round the impact face (wide, and
/// how far it stands out); the tapered housing's size where it leaves the
/// head; and how its edges are bevelled.
const CHUTE: f64 = 1350.0 * MM;
const HEAD_LENGTH: f64 = 420.0 * MM;
const PLATE_ACROSS: f64 = 400.0 * MM;
const PLATE_UP: f64 = 640.0 * MM;
const RIM: f64 = 28.0 * MM;
const RIM_OUT: f64 = 35.0 * MM;
const HOUSING: [f64; 2] = [140.0 * MM, 230.0 * MM];
const HEAD_BEVEL: f64 = 10.0 * MM;
/// Chevron stripes across an impact face, and across the marker on the
/// rail behind the head (its length along the rail).
const STRIPES: usize = 10;
const MARKER_STRIPES: usize = 6;
const MARKER_LENGTH: f64 = 300.0 * MM;
/// A ground strut: a steel channel at the ground, from the head's post to
/// the first line post; its width and height. And the anchor cable's
/// radius.
const STRUT: [f64; 2] = [75.0 * MM, 30.0 * MM];
const CABLE: f64 = 10.0 * MM;
/// A rounded end shoe's radius (the curl, to the rail's crests) and how
/// far in from it the first post stands.
const SHOE_RADIUS: f64 = 300.0 * MM;
const SHOE_POST: f64 = 0.7;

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

    /// How tall a blockout is: a little taller than the rail, so its I
    /// shows over the rail's top.
    fn block_height(self) -> f64 {
        self.height() + BLOCK_PROUD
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
    /// Turned down into a patch of bare soil, flaring away from the road.
    #[default]
    TurnedDown,
    /// An energy-absorbing extruder head with a striped impact face.
    ExtruderHead,
    /// A rounded end shoe: the rail curled back away from the road.
    Rounded,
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
/// front `face` units out on `side`'s side, ended as `ends` says. A
/// turned-down end reads the ground through `ground` (world X, Z to its
/// height), so its tip goes under it where it falls away from the road.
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
    ground: &dyn Fn(DVec2) -> Option<f64>,
    out: &mut Vec<Piece>,
) -> Result<(), String> {
    let sign = if flip { -1.0 } else { 1.0 };
    let turned = !closed && ends == Ends::TurnedDown;
    let headed = !closed && ends == Ends::ExtruderHead;
    let rounded = !closed && ends == Ends::Rounded;
    let rail_foot = foot + rail.bottom();
    // The ground's height `along` the line, `x` out from it: read, or the
    // line's own foot off the terrain.
    let ground_at = |along: f64, x: f64| -> f64 {
        let (p, way) = point_at(open, along);
        let at = p + right_of(way) * sign * x;
        ground(DVec2::new(at.x, at.z)).unwrap_or(p.y + foot)
    };
    // How much lower than the line's foot the ground is at each end's
    // flared tip: a turned-down end goes that much further down.
    let drop = |end: f64| -> f64 {
        let (p, _) = point_at(open, end);
        (p.y + foot - ground_at(end, face + FLARE + DEPTH / 2.0)).max(0.0)
    };
    let drops = if turned { [drop(a), drop(b)] } else { [0.0; 2] };
    // How far the rail comes down, and flares away from the road, `along`
    // the line: only near a turned-down end.
    let bend = |along: f64| -> (f64, f64) {
        if !turned {
            return (0.0, 0.0);
        }
        let (from_end, drop) = if along - a < b - along {
            (along - a, drops[0])
        } else {
            (b - along, drops[1])
        };
        let t = (from_end / TURN_DOWN).clamp(0.0, 1.0);
        let s = 1.0 - t * t * (3.0 - 2.0 * t);
        (
            (rail.bottom() + rail.height() + TIP_BURY + drop) * s,
            FLARE * s,
        )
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
    // An extruder head's housing takes the rail's last stretch at each
    // end.
    let (from, to) = if headed {
        (a + HEAD_LENGTH, b - HEAD_LENGTH)
    } else {
        (a, b)
    };
    let mut rails = profile::sweep(
        &rail_profile(rail, face, rail_foot),
        &bent(from, to),
        &how(closed),
    )?;

    // Splices: the next panel lapped over this one, and its bolts.
    let mut bolts = Body::default();
    let lapped = rail_profile(rail, face - STEEL, rail_foot);
    let mut splice = from + PANEL;
    while splice + LAP < to {
        let lap = bent(splice - LAP / 2.0, splice + LAP / 2.0);
        if lap.len() >= 2 {
            add(&mut rails, profile::sweep(&lapped, &lap, &how(false))?);
        }
        for column in [-SPLICE_COLUMNS, SPLICE_COLUMNS] {
            let (p, right) = frame(splice + column);
            for &y in &rail.splice_rows() {
                let x = face - STEEL + rail.set_back(y);
                let at = p + right * x + DVec3::Y * (rail_foot + y);
                add(&mut bolts, bolt(at, -right));
            }
        }
        splice += PANEL;
    }
    if rounded {
        for (end, inward) in [(a, 1.0), (b, -1.0)] {
            add(
                &mut rails,
                end_shoe(rail, open, end, inward, face, rail_foot, sign, flip)?,
            );
        }
    }
    put(
        out,
        steel_piece("Guardrails", rails, GALVANIZED_MATERIAL, RAIL_TINT, true),
    );

    // Posts, each with a blockout and the bolt through the rail into it.
    let mut posts = Body::default();
    let mut blocks = Body::default();
    let (first, last) = if closed {
        (0.0, b)
    } else if turned {
        (a + TURN_DOWN * 0.3, b - TURN_DOWN * 0.3)
    } else if headed {
        (a + CHUTE + 0.6, b - CHUTE - 0.6)
    } else {
        (a + SHOE_POST, b - SHOE_POST)
    };
    let span = (last - first).max(0.0);
    let gaps = (span / POST_SPACING).round().max(1.0);
    let step = span / gaps;
    let block_x = face + DEPTH + LIP;
    let post_x = block_x + BLOCK_DEPTH;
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
        // Heights from here on are over the bent point `p`: the ground is
        // `down` further below it than the line's foot.
        let ground_here = foot + down;
        let top = if bending {
            rail_foot + rail.height() * 0.35
        } else {
            rail_foot + rail.height() + POST_PROUD
        };
        add(
            &mut posts,
            i_section(
                p + right * post_x,
                right,
                (ground_here - BURY, top),
                ground_here,
                POST_DEPTH,
                POST_WIDTH,
                FLANGE,
                WEB,
            ),
        );
        if bending {
            continue;
        }
        let mid = rail_foot + rail.height() / 2.0;
        add(
            &mut blocks,
            i_section(
                p + right * block_x,
                right,
                (
                    mid - rail.block_height() / 2.0,
                    mid + rail.block_height() / 2.0,
                ),
                ground_here,
                BLOCK_DEPTH,
                POST_WIDTH,
                FLANGE,
                WEB,
            ),
        );
        for y in rail.valleys() {
            let x = face + rail.set_back(y);
            add(
                &mut bolts,
                bolt(p + right * x + DVec3::Y * (rail_foot + y), -right),
            );
        }
    }

    if headed {
        let posts_at = [(a, 1.0, first), (b, -1.0, last)];
        for (end, inward, line_post) in posts_at {
            let head = Head {
                rail,
                end,
                inward,
                face,
                foot,
                sign,
            };
            head.build(open, line_post, post_x, &mut posts, &mut bolts, out);
        }
    }
    if turned {
        let mut soil = Body::default();
        for (end, inward) in [(a, 1.0), (b, -1.0)] {
            // Where the rail's middle meets the ground, walking in from
            // the end.
            let mut at = end;
            for _ in 0..(TURN_DOWN * 10.0) as usize {
                let (p, _) = frame(at);
                let middle = p.y + rail_foot + rail.height() / 2.0;
                if middle >= ground_at(at, face + bend(at).1 + DEPTH / 2.0) {
                    break;
                }
                at += inward * 0.1;
            }
            let (p, way) = point_at(open, at);
            let right = right_of(way) * sign;
            let spot = p + right * (face + bend(at).1 + DEPTH / 2.0);
            let height = ground(DVec2::new(spot.x, spot.z)).unwrap_or(p.y + foot);
            add(
                &mut soil,
                soil_patch(ground, DVec3::new(spot.x, height, spot.z), way, right),
            );
        }
        put(
            out,
            piece("GuardrailSoil", soil, Material::Sand, SOIL, false),
        );
    }
    put(
        out,
        steel_piece("GuardrailPosts", posts, WEATHERED_MATERIAL, POST_TINT, true),
    );
    put(
        out,
        steel_piece(
            "GuardrailBlockouts",
            blocks,
            GALVANIZED_MATERIAL,
            POST_TINT,
            true,
        ),
    );
    put(
        out,
        steel_piece(
            "GuardrailBolts",
            bolts,
            WEATHERED_MATERIAL,
            RAIL_TINT,
            false,
        ),
    );
    Ok(())
}

/// A galvanized steel piece: Metal, drawn with the material file `variant`.
fn steel_piece(
    name: &'static str,
    body: Body,
    variant: &str,
    tint: Color3,
    collides: bool,
) -> Piece {
    let mut piece = piece(name, body, Material::Metal, tint, collides);
    piece.variant = variant.to_owned();
    piece
}

/// A button-head bolt at `at` facing `out`, its shade from a spot of the
/// weathered map picked by where it is.
fn bolt(at: DVec3, out: DVec3) -> Body {
    let hash = ((at.x * 12.9898 + at.z * 78.233 + at.y * 37.719).sin() * 43_758.545)
        .fract()
        .abs();
    bolt_head(at, out, BOLT, BOLT_PROUD, [hash, BOLT_SHADE])
}

/// A patch of bare soil round `centre` (on the ground), where a
/// turned-down end goes into it, the line running `way` there and `right`
/// away from the road: a low heap, ragged at its edge, lying on the ground
/// as `ground` (world X, Z to its height) reads it.
fn soil_patch(
    ground: &dyn Fn(DVec2) -> Option<f64>,
    centre: DVec3,
    way: DVec3,
    right: DVec3,
) -> Body {
    const SIDES: usize = 16;
    const RINGS: usize = 3;
    let ragged = |k: usize| {
        let seed = (centre.x * 3.1 + centre.z * 1.3 + k as f64 * 1.7).sin() * 43_758.545;
        0.8 + 0.35 * seed.fract().abs()
    };
    let mut positions = vec![centre + DVec3::Y * SOIL_HEAP];
    for ring in 1..=RINGS {
        let t = ring as f64 / RINGS as f64;
        for k in 0..SIDES {
            let angle = std::f64::consts::TAU * k as f64 / SIDES as f64;
            let r = t * if ring == RINGS { ragged(k) } else { 1.0 };
            let flat = centre
                + way * (angle.cos() * SOIL_ALONG * r)
                + right * (angle.sin() * SOIL_ACROSS * r);
            let g = ground(DVec2::new(flat.x, flat.z)).unwrap_or(centre.y);
            // Heaped in the middle; its edge a little under the ground, so
            // it shows no seam where the ground isn't level.
            let heap = SOIL_HEAP * (1.0 - t * t) - 0.03 * t;
            positions.push(DVec3::new(flat.x, g + heap, flat.z));
        }
    }
    let index = |ring: usize, k: usize| {
        if ring == 0 {
            0
        } else {
            1 + (ring - 1) * SIDES + k % SIDES
        }
    };
    let mut triangles = Vec::new();
    for k in 0..SIDES {
        triangles.push([0, index(1, k), index(1, k + 1)]);
        for ring in 1..RINGS {
            let (a, b) = (index(ring, k), index(ring, k + 1));
            let (c, d) = (index(ring + 1, k + 1), index(ring + 1, k));
            triangles.push([a, d, c]);
            triangles.push([a, c, b]);
        }
    }
    // Every triangle facing up, and smooth normals from them.
    let mut normals = vec![DVec3::ZERO; positions.len()];
    for t in &mut triangles {
        let mut n = (positions[t[1]] - positions[t[0]]).cross(positions[t[2]] - positions[t[0]]);
        if n.y < 0.0 {
            t.swap(1, 2);
            n = -n;
        }
        for &i in t.iter() {
            normals[i] += n;
        }
    }
    Body {
        positions: positions
            .iter()
            .map(|p| [p.x as f32, p.y as f32, p.z as f32])
            .collect(),
        normals: normals
            .iter()
            .map(|n| {
                let n = n.try_normalize().unwrap_or(DVec3::Y);
                [n.x as f32, n.y as f32, n.z as f32]
            })
            .collect(),
        uvs: positions
            .iter()
            .map(|p| [(p.x / 8.0) as f32, (p.z / 8.0) as f32])
            .collect(),
        indices: triangles.iter().flatten().map(|&i| i as u32).collect(),
        ..Body::default()
    }
}

/// A rounded end shoe at the end of a run `end` along `open`, the rail
/// running `inward` (+1 along the line, -1 back) from it: the rail's
/// profile carried round a half turn away from the road, so its end
/// curls back on itself.
#[allow(clippy::too_many_arguments)]
fn end_shoe(
    rail: Rail,
    open: &[DVec3],
    end: f64,
    inward: f64,
    face: f64,
    rail_foot: f64,
    sign: f64,
    flip: bool,
) -> Result<Body, String> {
    const STEPS: usize = 12;
    let (p, way) = point_at(open, end);
    let right = right_of(way) * sign;
    let centre = p + right * (face + SHOE_RADIUS);
    let mut path: Vec<DVec3> = (0..=STEPS)
        .map(|k| {
            let turn = std::f64::consts::PI * k as f64 / STEPS as f64;
            centre - right * (SHOE_RADIUS * turn.cos()) - way * (inward * SHOE_RADIUS * turn.sin())
        })
        .collect();
    // The path runs the way the rail does where it joins it.
    if inward > 0.0 {
        path.reverse();
    }
    let how = Sweep {
        flip,
        tile: 8.0,
        ..Sweep::default()
    };
    profile::sweep(&rail_profile(rail, 0.0, rail_foot), &path, &how)
}

/// An extruder head at the end of a run `end` along a road's line, the
/// rail running `inward` (+1 along the line, -1 back) from it, its crests'
/// front `face` out on `sign`'s side over the line's foot `foot`.
struct Head {
    rail: Rail,
    end: f64,
    inward: f64,
    face: f64,
    foot: f64,
    sign: f64,
}

impl Head {
    /// The head: a bevelled impact head with a rimmed face striped in
    /// yellow and black facing oncoming traffic, a housing tapering from
    /// it onto the rail, a striped marker on the rail behind it, and under
    /// it a post, a ground strut to the first line post (at `line_post`
    /// along the line, its front `post_x` out) and an anchor cable from
    /// the post's foot to the rail. The posts and strut go in `posts`, the
    /// cable in `cables`.
    fn build(
        &self,
        open: &[DVec3],
        line_post: f64,
        post_x: f64,
        posts: &mut Body,
        cables: &mut Body,
        out: &mut Vec<Piece>,
    ) {
        let rail = self.rail;
        let (p, way) = point_at(open, self.end);
        let inn = way * self.inward;
        let right = right_of(way) * self.sign;
        // A point `along` in from the head's nose, `x` out from the line
        // and `y` over it.
        let at = |along: f64, x: f64, y: f64| p + inn * along + right * x + DVec3::Y * y;
        let rail_foot = self.foot + rail.bottom();
        let x_c = self.face + (DEPTH + LIP) / 2.0;
        let y_c = rail_foot + rail.height() / 2.0;
        let y_head = y_c - 40.0 * MM;
        let mut steel = Body::default();

        // The impact head and the rim standing out round its face.
        // Taller over a thrie-beam, so the housing still tapers from it.
        let head = [
            PLATE_ACROSS / 2.0,
            PLATE_UP.max(rail.height() + 200.0 * MM) / 2.0,
        ];
        add(
            &mut steel,
            bar(
                at(0.0, x_c, y_head),
                at(HEAD_LENGTH, x_c, y_head),
                right,
                head,
                head,
                HEAD_BEVEL,
                0.0,
            ),
        );
        let rims = [
            (0.0, head[1] - RIM / 2.0, [head[0], RIM / 2.0]),
            (0.0, -head[1] + RIM / 2.0, [head[0], RIM / 2.0]),
            (head[0] - RIM / 2.0, 0.0, [RIM / 2.0, head[1] - RIM]),
            (-head[0] + RIM / 2.0, 0.0, [RIM / 2.0, head[1] - RIM]),
        ];
        for (dx, dy, half) in rims {
            add(
                &mut steel,
                bar(
                    at(0.0, x_c + dx, y_head + dy),
                    at(-RIM_OUT, x_c + dx, y_head + dy),
                    right,
                    half,
                    half,
                    4.0 * MM,
                    0.0,
                ),
            );
        }

        // The housing, tapering from the head onto the rail.
        let wide = [HOUSING[0], HOUSING[1].max(rail.height() / 2.0 + 60.0 * MM)];
        let narrow = [
            (DEPTH + LIP) / 2.0 + 30.0 * MM,
            rail.height() / 2.0 + 30.0 * MM,
        ];
        add(
            &mut steel,
            bar(
                at(HEAD_LENGTH, x_c, y_c),
                at(CHUTE, x_c, y_c),
                right,
                wide,
                narrow,
                8.0 * MM,
                0.0,
            ),
        );

        // The marker on the rail's road side behind the housing: a thin
        // plate, striped.
        let marker_from = CHUTE + 0.1;
        let marker_half = [MARKER_LENGTH / 2.0, rail.height() * 0.4];
        let plate_x = self.face - 4.0 * MM;
        add(
            &mut steel,
            bar(
                at(marker_from, plate_x, y_c),
                at(marker_from + MARKER_LENGTH, plate_x, y_c),
                right,
                [3.0 * MM, marker_half[1]],
                [3.0 * MM, marker_half[1]],
                1.0 * MM,
                0.0,
            ),
        );
        put(
            out,
            steel_piece(
                "GuardrailTerminals",
                steel,
                GALVANIZED_MATERIAL,
                HEAD_TINT,
                true,
            ),
        );

        let [mut yellow, mut black] = stripes(
            at(-1.5 * MM, x_c, y_head),
            (right, DVec3::Y),
            [head[0] - RIM, head[1] - RIM],
            -inn,
            STRIPES,
        );
        let [marker_yellow, marker_black] = stripes(
            at(marker_from + MARKER_LENGTH / 2.0, plate_x - 4.5 * MM, y_c),
            (inn, DVec3::Y),
            marker_half,
            -right,
            MARKER_STRIPES,
        );
        add(&mut yellow, marker_yellow);
        add(&mut black, marker_black);
        put(
            out,
            piece(
                "GuardrailChevrons",
                yellow,
                Material::Plastic,
                CHEVRON_YELLOW,
                false,
            ),
        );
        put(
            out,
            piece(
                "GuardrailChevronsDark",
                black,
                Material::Plastic,
                CHEVRON_BLACK,
                false,
            ),
        );

        // The head's post, straight behind the rail under the housing.
        let post_along = HEAD_LENGTH + 0.45;
        let post_front = self.face + DEPTH + LIP;
        let post_top = y_c - wide[1] + 0.05;
        add(
            posts,
            i_section(
                at(post_along, post_front, 0.0),
                right,
                (self.foot - BURY, post_top),
                self.foot,
                POST_DEPTH,
                POST_WIDTH,
                FLANGE,
                WEB,
            ),
        );
        // The ground strut, from it to the first line post's foot.
        let post_middle = POST_DEPTH / 2.0;
        let (far, far_way) = point_at(open, line_post);
        let far_right = right_of(far_way) * self.sign;
        let strut_y = self.foot + STRUT[1] / 2.0;
        let strut_from = at(post_along, post_front + post_middle, strut_y);
        let strut_to = far + far_right * (post_x + post_middle) + DVec3::Y * strut_y;
        add(
            posts,
            bar(strut_from, strut_to, right, STRUT, STRUT, 3.0 * MM, 0.0),
        );
        // The anchor cable, from the head post's foot to the back of the
        // rail at the first line post.
        let cable_from = at(post_along, post_front + post_middle, self.foot + 0.12);
        let cable_to = far + far_right * (self.face + DEPTH + LIP + CABLE) + DVec3::Y * y_c;
        let cable = [CABLE, CABLE];
        add(
            cables,
            bar(cable_from, cable_to, right, cable, cable, CABLE * 0.6, 0.0),
        );
    }
}
