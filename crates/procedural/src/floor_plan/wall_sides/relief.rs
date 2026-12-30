//! Real depth for the finishes that have it, on top of their textured
//! skins (Paul's reference sheets show siding with shadow lines, not flat
//! walls): lap siding's and wood shingles' courses, each thicker at its
//! foot so it overlaps the one below; board and batten's battens over the
//! joints; ribbed metal's ribs; wainscoting's chair rail; brick's bricks,
//! fieldstone's stones and board-formed concrete's form panels (`units.rs`).
//!
//! Each is made of straight prisms (a cross-section carried along or up
//! the wall) cut to the skin's pieces, so it stops at doors and windows
//! as the skin does. One face's prisms are one mesh ([`Look::Swept`]),
//! drawn with the finish's material file. Its texture coordinates are the
//! skin's (across from where the face's line crosses the plan's origin,
//! down from the plan's ground, `TILE_SIZE` a copy), so the boards, ribs
//! and battens stand where the texture draws them.

use std::sync::Arc;

use axcenity_mesh_edit::profile::Body;
use glam::{Vec2, Vec3};

use super::Finish;

mod units;
use crate::building::{Block, Look, Swept, TILE_SIZE};
use crate::floor_plan::cladding::SkinEnd;
use crate::floor_plan::finish::Face;
pub use units::Units;

/// What stands out of a finish's face. Cross-sections are (across, out)
/// in units, out from the skin's face, their corners anticlockwise.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Relief {
    /// Courses `spacing` tall up the wall, a course's foot every
    /// `spacing` from `phase` above the plan's ground, each `butt` thick
    /// at its foot and `thin` at its top.
    Courses {
        phase: f32,
        spacing: f32,
        butt: f32,
        thin: f32,
    },
    /// Strips running up the wall `spacing` apart, one's middle `phase`
    /// along from where the face's line crosses the plan's origin,
    /// `section` across each (across from its middle).
    Strips {
        phase: f32,
        spacing: f32,
        section: &'static [[f32; 2]],
    },
    /// One rail along the wall, `section` its (height above the floor,
    /// out) corners.
    Rail { section: &'static [[f32; 2]] },
    /// Bands running along the wall, a band's foot every `spacing` from
    /// `phase` above the plan's ground, the `k`th band's (up from its
    /// foot, out) corners `sections[k]`, taking them in turn (counted from
    /// the plan's ground, so each band keeps its own as the texture
    /// does): shiplap's boards, a log wall's logs of a few thicknesses.
    /// Corner boards over its ends if `corner_boards`.
    Bands {
        phase: f32,
        spacing: f32,
        sections: &'static [&'static [[f32; 2]]],
        corner_boards: bool,
    },
    /// Each brick, stone or panel of `set` standing `out` from the face,
    /// its front `bevel` in from its foot all round (`units.rs`).
    Units { set: Units, out: f32, bevel: f32 },
}

impl Relief {
    /// Whether its ends want a corner board over them (boards and ribs
    /// do; masonry's units are cut flush at the corner).
    pub fn wants_corner_boards(self) -> bool {
        match self {
            Relief::Courses { .. } | Relief::Strips { .. } => true,
            Relief::Bands { corner_boards, .. } => corner_boards,
            Relief::Rail { .. } | Relief::Units { .. } => false,
        }
    }

    /// How far its furthest point stands out of its skin's face.
    /// Whether it stops at a door's casing, which stands out past it
    /// (siding's courses, boards, battens and ribs), rather than running
    /// round the door with heads of its own (bricks, stones) or standing
    /// lower than the casing (a rail).
    pub fn butts_casings(self) -> bool {
        matches!(
            self,
            Relief::Courses { .. } | Relief::Strips { .. } | Relief::Bands { .. }
        )
    }

    pub fn out(self) -> f32 {
        let furthest = |section: &[[f32; 2]]| section.iter().map(|p| p[1]).fold(0.0, f32::max);
        match self {
            Relief::Courses { butt, thin, .. } => butt.max(thin),
            Relief::Strips { section, .. } | Relief::Rail { section } => furthest(section),
            Relief::Bands { sections, .. } => {
                sections.iter().map(|s| furthest(s)).fold(0.0, f32::max)
            }
            Relief::Units { out, .. } => out,
        }
    }
}

/// A batten 6 cm wide and 2.5 cm deep, slightly eased at its edges.
const BATTEN: &[[f32; 2]] = &[[-0.085, 0.0], [0.085, 0.0], [0.075, 0.07], [-0.075, 0.07]];

/// A ribbed metal sheet's rib: 12.5 cm at its foot, 2 cm deep.
const RIB: &[[f32; 2]] = &[[-0.18, 0.0], [0.18, 0.0], [0.08, 0.06], [-0.08, 0.06]];

/// A shiplap board, 16 to a copy (17.5 cm a board): flat, 1.4 cm thick,
/// its foot rabbeted back 1 cm over the board below to leave the shadow
/// gap.
const SHIPLAP: &[[f32; 2]] = &[[0.03, 0.0], [0.5, 0.0], [0.5, 0.04], [0.04, 0.04]];

/// A tongue-and-groove board, 14 cm across and 1 cm proud, butting the
/// next tightly with a fine V (3 mm each side) where their edges are
/// chamfered.
const TONGUE_AND_GROOVE: &[[f32; 2]] = &[[-0.2, 0.0], [0.2, 0.0], [0.192, 0.03], [-0.192, 0.03]];

/// A log wall's logs, 9 to a copy (31 cm a course), each round in front
/// (flattened a little, as logs laid in a wall look) and meeting the next
/// at a tight dark joint: a thick one (29.7 cm, 10.5 cm out), a middling
/// one (28.4 cm, 9.5 cm out) and a thin one (27 cm, 8.4 cm out).
const LOG_THICK: &[[f32; 2]] = &[
    [0.019, 0.000],
    [0.869, 0.000],
    [0.849, 0.093],
    [0.788, 0.176],
    [0.694, 0.243],
    [0.576, 0.285],
    [0.444, 0.300],
    [0.313, 0.285],
    [0.195, 0.243],
    [0.101, 0.176],
    [0.040, 0.093],
];
const LOG_MIDDLING: &[[f32; 2]] = &[
    [0.039, 0.000],
    [0.849, 0.000],
    [0.830, 0.083],
    [0.772, 0.159],
    [0.682, 0.218],
    [0.570, 0.257],
    [0.444, 0.270],
    [0.319, 0.257],
    [0.206, 0.218],
    [0.117, 0.159],
    [0.059, 0.083],
];
const LOG_THIN: &[[f32; 2]] = &[
    [0.059, 0.000],
    [0.829, 0.000],
    [0.811, 0.074],
    [0.756, 0.141],
    [0.671, 0.194],
    [0.563, 0.228],
    [0.444, 0.240],
    [0.325, 0.228],
    [0.218, 0.194],
    [0.133, 0.141],
    [0.078, 0.074],
];

/// The copy's 9 logs from its foot up (`bake.py` `logs` draws them the
/// same), so no two neighbours or courses look the same thickness for
/// long.
const LOGS: &[&[[f32; 2]]] = &[
    LOG_THICK,
    LOG_MIDDLING,
    LOG_THICK,
    LOG_THIN,
    LOG_MIDDLING,
    LOG_THICK,
    LOG_THIN,
    LOG_THICK,
    LOG_MIDDLING,
];

/// A chair rail over the wainscot's top rail, its top at the wainscot's
/// (`WAINSCOT_HEIGHT`, 0.91 m): 5.6 cm tall, 3 cm out at its rounded nose.
const CHAIR_RAIL: &[[f32; 2]] = &[
    [2.6, 0.0],
    [2.6, 0.05],
    [2.564, 0.085],
    [2.484, 0.085],
    [2.44, 0.05],
    [2.44, 0.0],
];

impl Finish {
    /// What stands out of it, where its texture draws boards, battens or
    /// ribs (`assets/finishes/bake.py`'s maps: 16 courses, battens or ribs
    /// to a copy, so `spacing` is 0.5, at the phases its normal maps show).
    pub fn relief(self) -> Option<Relief> {
        Some(match self {
            Finish::LapSiding => Relief::Courses {
                phase: 0.47,
                spacing: 0.5,
                butt: 0.085,
                thin: 0.012,
            },
            Finish::WoodShingles => Relief::Courses {
                phase: 0.0,
                spacing: 0.5,
                butt: 0.05,
                thin: 0.01,
            },
            Finish::BoardAndBatten => Relief::Strips {
                phase: 0.01,
                spacing: 0.5,
                section: BATTEN,
            },
            Finish::MetalCladding => Relief::Strips {
                phase: 0.25,
                spacing: 0.5,
                section: RIB,
            },
            Finish::Wainscoting => Relief::Rail {
                section: CHAIR_RAIL,
            },
            // Bricks stand 1 cm out of their mortar, stones 2.5 cm, the
            // concrete's form panels 4 mm out of their joints.
            Finish::Brick => Relief::Units {
                set: Units::Brick,
                out: 0.03,
                bevel: 0.008,
            },
            Finish::Fieldstone => Relief::Units {
                set: Units::Fieldstone,
                out: 0.07,
                bevel: 0.035,
            },
            Finish::Concrete => Relief::Units {
                set: Units::Concrete,
                out: 0.012,
                bevel: 0.006,
            },
            // Cut stone stands 1.5 cm out of its fine joints, ledgestone's
            // split stones 1 cm out of their narrow gaps, blocks 2 mm out
            // of their tooled joints, painted brick 5 mm out of its filled
            // joints, limewashed brick as the red brick's own bricks.
            Finish::Ashlar => Relief::Units {
                set: Units::Ashlar,
                out: 0.045,
                bevel: 0.012,
            },
            Finish::Ledgestone => Relief::Units {
                set: Units::Ledgestone,
                out: 0.03,
                bevel: 0.006,
            },
            Finish::ConcreteBlock => Relief::Units {
                set: Units::ConcreteBlock,
                out: 0.006,
                bevel: 0.003,
            },
            Finish::PaintedBrick => Relief::Units {
                set: Units::PaintedBrick,
                out: 0.015,
                bevel: 0.01,
            },
            Finish::LimewashedBrick => Relief::Units {
                set: Units::Brick,
                out: 0.025,
                bevel: 0.01,
            },
            // The wooden walls: half-timber's timbers 1 cm proud of their
            // plaster infill, shiplap's boards over their shadow gaps,
            // tongue and groove's V-jointed boards, fish-scale shingles'
            // round butts 1.4 cm thick, a log wall's round logs.
            Finish::HalfTimber => Relief::Units {
                set: Units::HalfTimber,
                out: 0.03,
                bevel: 0.006,
            },
            Finish::Shiplap => Relief::Bands {
                phase: 0.0,
                spacing: 0.5,
                sections: &[SHIPLAP],
                corner_boards: true,
            },
            Finish::TongueAndGroove => Relief::Strips {
                phase: 0.2,
                spacing: 0.4,
                section: TONGUE_AND_GROOVE,
            },
            Finish::FishScaleShingles => Relief::Units {
                set: Units::FishScale,
                out: 0.04,
                bevel: 0.004,
            },
            Finish::Logs => Relief::Bands {
                phase: 0.0,
                spacing: 8.0 / 9.0,
                sections: LOGS,
                corner_boards: false,
            },
            _ => return None,
        })
    }
}

/// One skin piece as relief sees it: across (`from`, `to`) along `u`, up
/// (`low`, `high`), its face `out` along `n` from the plan's origin. A
/// piece that isn't a box (a gable's triangle) has `cuts` too: the edges
/// of its convex outline (across, up), anticlockwise, which each solid on
/// it is cut to.
struct Piece {
    u: Vec3,
    n: Vec3,
    from: f32,
    to: f32,
    low: f32,
    high: f32,
    out: f32,
    cuts: Vec<[Vec2; 2]>,
}

impl Piece {
    /// A skin block (its visible face its +Z, X along the face).
    fn of(block: &Block) -> Piece {
        let u = block.rotation * Vec3::X;
        let n = block.rotation * Vec3::Z;
        let across = block.center.dot(u);
        Piece {
            u,
            n,
            from: across - block.size.x / 2.0,
            to: across + block.size.x / 2.0,
            low: block.center.y - block.size.y / 2.0,
            high: block.center.y + block.size.y / 2.0,
            out: block.center.dot(n) + block.size.z / 2.0,
            cuts: Vec::new(),
        }
    }

    /// How far inside its `cut` (across, up) the point `p` is: 0 on its
    /// line, negative outside it.
    fn inside(&self, [a, b]: [Vec2; 2], p: Vec3) -> f32 {
        (b - a)
            .normalize_or_zero()
            .perp_dot(Vec2::new(p.dot(self.u), p.y) - a)
    }

    /// The point `across` along, `up` above the ground and `out` from the
    /// piece's face.
    fn at(&self, across: f32, up: f32, out: f32) -> Vec3 {
        self.u * across + Vec3::Y * up + self.n * (self.out + out)
    }
}

/// Units across and up a square of bricks, stones or form panels is
/// ([`Relief::Units`]): each square its own block, so each drops out to
/// the flat picture under it by itself once the camera is
/// [`RELIEF_DRAWN`] from its middle (`drawn_near_only` in `lib.rs`),
/// before a 1 cm joint is thinner than a pixel and the joints alias into
/// arcs across a wall from further off (2026-12-25). 2.8 m: 1.4 m
/// squares were four times the parts, and a street of 20 brick houses
/// took 4.6 times the draws and the scene's CPU time of one block a face.
pub const RELIEF_TILE: f32 = 8.0;

/// How far from a square's middle, in units, its bricks or stones are
/// drawn ([`RELIEF_TILE`]): 7 m, so they go between about 5 and 9 m off,
/// fading out over the last tenth. Past it a square costs no draw at all
/// (`Model::drawn_within`).
pub const RELIEF_DRAWN: f32 = 20.0;

/// How far from its middle a relief block drawn with the material file
/// `file` is drawn ([`axcenity_assets::Model::drawn_within`]):
/// [`RELIEF_DRAWN`] for a finish's whose relief is its units (bricks,
/// stones, blocks, a [`RELIEF_TILE`] square a block), 0 (as far as its
/// size on screen keeps it) for the rest, a face a block: siding's
/// courses read from further off.
pub(crate) fn relief_drawn_within(file: Option<&str>) -> f32 {
    let units = Finish::ALL.into_iter().any(|finish| {
        matches!(finish.relief(), Some(Relief::Units { .. }))
            && finish
                .material_file()
                .is_some_and(|own| Some(own.as_str()) == file)
    });
    if units { RELIEF_DRAWN } else { 0.0 }
}

/// `relief` on the skin `pieces` of one face, drawn as `look` (theirs):
/// one block, a block a [`RELIEF_TILE`] square for units, or none when
/// nothing of it fits on them.
pub(in crate::floor_plan) fn relief_block(
    relief: Relief,
    pieces: &[Block],
    look: &Look,
) -> Vec<Block> {
    let Look::Part {
        material,
        color,
        variant,
        ..
    } = look
    else {
        return Vec::new();
    };
    // Not on a corner's post (`cladding::skin`), too narrow to carry any.
    let pieces: Vec<Piece> = pieces
        .iter()
        // Boxes only: a shaped hole's fill is a mesh (`openings::shaped`).
        // Nor on the wedges round a sharp corner.
        .filter(|block| matches!(block.look, Look::Part { wedge: false, .. }))
        .map(Piece::of)
        .filter(|piece| piece.to - piece.from >= 0.05)
        .collect();
    tiled(relief, &pieces)
        .into_iter()
        .filter_map(|body| of_body("Relief", body, *material, *color, variant.clone()))
        .collect()
}

/// `relief` over `pieces`: one body, or one a [`RELIEF_TILE`] square for
/// units, each unit in the square its middle is in.
fn tiled(relief: Relief, pieces: &[Piece]) -> Vec<Body> {
    if !matches!(relief, Relief::Units { .. }) {
        let mut body = Body::default();
        for piece in pieces {
            relief_on(&mut body, relief, piece);
        }
        return vec![body];
    }
    let Relief::Units { set, out, bevel } = relief else {
        unreachable!("units only, from here")
    };
    let mut squares = std::collections::BTreeMap::new();
    for piece in pieces {
        units::lay(&mut squares, Some(RELIEF_TILE), piece, set, (out, bevel));
    }
    squares
        .into_values()
        .filter(|body| !body.indices.is_empty())
        .collect()
}

/// `relief` over `piece`, added to `body`.
fn relief_on(body: &mut Body, relief: Relief, piece: &Piece) {
    match relief {
        Relief::Courses {
            phase,
            spacing,
            butt,
            thin,
        } => {
            let first = ((piece.low - phase) / spacing).floor() as i32;
            let last = ((piece.high - phase) / spacing).ceil() as i32;
            for k in first..last {
                let foot = phase + k as f32 * spacing;
                let course = [
                    Vec2::new(foot, 0.0),
                    Vec2::new(foot + spacing, 0.0),
                    Vec2::new(foot + spacing, thin),
                    Vec2::new(foot, butt),
                ];
                let section = clipped(&course, piece.low, piece.high);
                along(body, piece, &section);
            }
        }
        Relief::Strips {
            phase,
            spacing,
            section,
        } => {
            let reach = section.iter().map(|p| p[0].abs()).fold(0.0, f32::max);
            let first = ((piece.from - reach - phase) / spacing).ceil() as i32;
            let last = ((piece.to + reach - phase) / spacing).floor() as i32;
            for k in first..=last {
                let middle = phase + k as f32 * spacing;
                let strip: Vec<Vec2> = section
                    .iter()
                    .map(|&[x, y]| Vec2::new(middle + x, y))
                    .collect();
                let section = clipped(&strip, piece.from, piece.to);
                up(body, piece, &section);
            }
        }
        Relief::Rail { section } => {
            let rail: Vec<Vec2> = section.iter().map(|&[y, out]| Vec2::new(y, out)).collect();
            let section = clipped(&rail, piece.low, piece.high);
            along(body, piece, &section);
        }
        Relief::Bands {
            phase,
            spacing,
            sections,
            ..
        } => {
            let first = ((piece.low - phase) / spacing).floor() as i32 - 1;
            let last = ((piece.high - phase) / spacing).ceil() as i32;
            for k in first..last {
                let foot = phase + k as f32 * spacing;
                let band: Vec<Vec2> = sections[k.rem_euclid(sections.len() as i32) as usize]
                    .iter()
                    .map(|&[y, out]| Vec2::new(foot + y, out))
                    .collect();
                let section = clipped(&band, piece.low, piece.high);
                along(body, piece, &section);
            }
        }
        Relief::Units { set, out, bevel } => {
            let mut bodies = std::collections::BTreeMap::new();
            units::lay(&mut bodies, None, piece, set, (out, bevel));
            if let Some(laid) = bodies.remove(&(0, 0)) {
                let first = body.positions.len() as u32;
                body.positions.extend(laid.positions);
                body.normals.extend(laid.normals);
                body.uvs.extend(laid.uvs);
                body.indices.extend(laid.indices.iter().map(|i| i + first));
                body.pieces.extend(laid.pieces);
            }
        }
    }
}

/// The convex polygon `points` cut to where `keep` is at least 0 (a
/// straight line's side, `keep` linear).
fn cut(points: Vec<Vec2>, keep: impl Fn(Vec2) -> f32) -> Vec<Vec2> {
    let mut out = Vec::new();
    for i in 0..points.len() {
        let (a, b) = (points[i], points[(i + 1) % points.len()]);
        let (ka, kb) = (keep(a), keep(b));
        if ka >= 0.0 {
            out.push(a);
        }
        if (ka >= 0.0) != (kb >= 0.0) {
            out.push(a + (b - a) * (ka / (ka - kb)));
        }
    }
    out
}

/// A flat face that isn't a box finished as a wall's outside is (a
/// gable's triangles over the wall): over the convex `outline` (across
/// along `u`, up; anticlockwise seen from outside, out along `n`), a skin
/// named `name` from `near` to `far` along `n` from the plan's origin in
/// `look`, its texture lined up with the walls' skins, and `relief` over
/// its face cut to the outline, so the bricks or siding courses carry on
/// up from the wall's below.
pub(in crate::floor_plan) fn face_finish(
    name: &'static str,
    (u, n): (Vec3, Vec3),
    outline: &[Vec2],
    (near, far): (f32, f32),
    relief: Option<Relief>,
    look: &Look,
) -> Vec<Block> {
    let Look::Part {
        material,
        color,
        variant,
        ..
    } = look
    else {
        return Vec::new();
    };
    if outline.len() < 3 {
        return Vec::new();
    }
    // Anticlockwise (across, up), its inside on each edge's left.
    let mut outline = outline.to_vec();
    let twice: f32 = (0..outline.len())
        .map(|i| outline[i].perp_dot(outline[(i + 1) % outline.len()]))
        .sum();
    if twice < 0.0 {
        outline.reverse();
    }
    let (lo, hi) = outline.iter().fold(
        (Vec2::splat(f32::MAX), Vec2::splat(f32::MIN)),
        |(lo, hi), &p| (lo.min(p), hi.max(p)),
    );
    let piece = Piece {
        u,
        n,
        from: lo.x,
        to: hi.x,
        low: lo.y,
        high: hi.y,
        out: far,
        cuts: Vec::new(),
    };
    let mut skin = Body::default();
    prism(
        &mut skin,
        &piece,
        &outline,
        |p, t| u * p.x + Vec3::Y * p.y + n * t,
        (near, far),
    );
    let mut out: Vec<Block> = of_body(name, skin, *material, *color, variant.clone())
        .into_iter()
        .collect();
    if let Some(relief) = relief {
        let k = outline.len();
        let cuts = (0..k).map(|i| [outline[i], outline[(i + 1) % k]]).collect();
        out.extend(
            tiled(relief, &[Piece { cuts, ..piece }])
                .into_iter()
                .filter_map(|body| of_body("Relief", body, *material, *color, variant.clone())),
        );
    }
    out
}

/// The part of a skin over its rectangle under a sloping wall top (a
/// wall with a `Rise`): from `low` (the rectangle's top) up to the line
/// from `tops.0` at `face`'s start to `tops.1` at its end, through the
/// skin's thickness (`near` to `far` out of the face), stopping round any
/// opening that reaches above `low`. One mesh named `name`, drawn as
/// `look` (the skin's), its texture lined up with the skin's. None when
/// the top is level.
pub(in crate::floor_plan) fn sloped_top(
    name: &'static str,
    face: &Face,
    low: f32,
    tops: (f32, f32),
    (near, far): (f32, f32),
    ends: (SkinEnd, SkinEnd),
    look: &Look,
) -> Option<Block> {
    let Look::Part {
        material,
        color,
        variant,
        ..
    } = look
    else {
        return None;
    };
    let length = face.a.distance(face.b);
    if (tops.0 - tops.1).abs() < 0.01 || length < 0.01 {
        return None;
    }
    let d = (face.b - face.a) / length;
    let (u, n) = (Vec3::new(d.x, 0.0, d.y), {
        let p = d.perp();
        Vec3::new(p.x, 0.0, p.y)
    });
    let origin = Vec3::new(face.a.x, 0.0, face.a.y);
    // Stopping at the corners as `cladding::skin` does (`ends`), with its
    // post closing an outside corner at the start carried on up.
    let (start, end) = (ends.0.at(low), length - ends.1.at(low));
    let top = |s: f32| (tops.0 + (tops.1 - tops.0) * s / length).max(low);
    let whole = vec![
        Vec2::new(start, low),
        Vec2::new(end, low),
        Vec2::new(end, top(end)),
        Vec2::new(start, top(start)),
    ];
    // Along the face: between openings from `low` up, over one from its
    // head up.
    let mut spans = Vec::new();
    let mut at = start;
    for &(from, to, _sill, head, reach) in &face.holes {
        let (from, to) = (from - reach, to + reach);
        if head <= low {
            continue;
        }
        spans.push((at, from, low));
        spans.push((from, to, head));
        at = to;
    }
    spans.push((at, end, low));
    let piece = Piece {
        u,
        n,
        from: start,
        to: end,
        low,
        high: tops.0.max(tops.1),
        out: 0.0,
        cuts: Vec::new(),
    };
    let mut body = Body::default();
    if face.reflex.0 && far > 0.0 && tops.0 > low + 0.01 && start == 0.0 {
        let post = [
            Vec2::new(-far, low),
            Vec2::new(0.0, low),
            Vec2::new(0.0, tops.0),
            Vec2::new(-far, tops.0),
        ];
        prism(
            &mut body,
            &piece,
            &post,
            |p, t| origin + u * p.x + Vec3::Y * p.y + n * t,
            (0.0, far),
        );
    }
    for (from, to, floor) in spans {
        let section = cut(clipped(&whole, from, to), |p| p.y - floor);
        prism(
            &mut body,
            &piece,
            &section,
            |p, t| origin + u * p.x + Vec3::Y * p.y + n * t,
            (near, far),
        );
    }
    of_body(name, body, *material, *color, variant.clone())
}

/// `section` (its x across, convex) cut to `low..high` across; empty
/// when too thin a sliver is left to draw.
fn clipped(section: &[Vec2], low: f32, high: f32) -> Vec<Vec2> {
    let points = cut(section.to_vec(), |p| p.x - low);
    let points = cut(points, |p| high - p.x);
    let (lo, hi) = points.iter().fold((f32::MAX, f32::MIN), |(lo, hi), p| {
        (lo.min(p.x), hi.max(p.x))
    });
    if points.len() < 3 || hi - lo < 0.005 {
        return Vec::new();
    }
    points
}

/// A prism of `section` (x up the wall, y out) along the whole piece.
fn along(body: &mut Body, piece: &Piece, section: &[Vec2]) {
    prism(
        body,
        piece,
        section,
        |p, t| piece.at(t, p.x, p.y),
        (piece.from, piece.to),
    );
}

/// A prism of `section` (x across, y out) up the whole piece.
fn up(body: &mut Body, piece: &Piece, section: &[Vec2]) {
    prism(
        body,
        piece,
        section,
        |p, t| piece.at(p.x, t, p.y),
        (piece.low, piece.high),
    );
}

/// The prism of the convex `section` carried from `start` to `end`, each
/// of its corners at `at(corner, t)`: its sides and its two ends, each
/// face flat, added to `body` (and its corners as one of its pieces).
fn prism(
    body: &mut Body,
    piece: &Piece,
    section: &[Vec2],
    at: impl Fn(Vec2, f32) -> Vec3,
    (start, end): (f32, f32),
) {
    if section.len() < 3 || end - start < 0.01 {
        return;
    }
    let ring = |t: f32| -> Vec<Vec3> { section.iter().map(|&p| at(p, t)).collect() };
    let (near, far) = (ring(start), ring(end));
    let n = section.len();
    let mut faces: Vec<Vec<Vec3>> = (0..n)
        .map(|i| {
            let j = (i + 1) % n;
            vec![near[i], near[j], far[j], far[i]]
        })
        .collect();
    let corners = near.iter().chain(&far).copied().collect();
    faces.push(near);
    faces.push(far);
    solid(body, piece, faces, corners);
}

/// The convex solid of flat `faces` (one may be left open, unseen), cut
/// to the piece's `cuts` and closed over each cut, added to `body` (and
/// its corners as one of its pieces).
fn solid(body: &mut Body, piece: &Piece, mut faces: Vec<Vec<Vec3>>, mut corners: Vec<Vec3>) {
    for &edge in &piece.cuts {
        let keep = |p: Vec3| piece.inside(edge, p);
        if faces.iter().flatten().all(|&p| keep(p) >= -1e-5) {
            continue;
        }
        let mut cap: Vec<Vec3> = Vec::new();
        faces = faces
            .into_iter()
            .filter_map(|corners| {
                let mut kept = Vec::new();
                for i in 0..corners.len() {
                    let (a, b) = (corners[i], corners[(i + 1) % corners.len()]);
                    let (ka, kb) = (keep(a), keep(b));
                    if ka >= 0.0 {
                        kept.push(a);
                    }
                    if (ka >= 0.0) != (kb >= 0.0) {
                        let p = a + (b - a) * (ka / (ka - kb));
                        kept.push(p);
                        cap.push(p);
                    }
                }
                (kept.len() >= 3).then_some(kept)
            })
            .collect();
        if faces.is_empty() {
            return;
        }
        corners.clear();
        // The cut's face: where the cut crosses the solid, round its middle.
        if cap.len() >= 3 {
            let centre = cap.iter().copied().sum::<Vec3>() / cap.len() as f32;
            let along = Vec3::new(edge[1].x - edge[0].x, edge[1].y - edge[0].y, 0.0);
            let along = (piece.u * along.x + Vec3::Y * along.y).normalize_or_zero();
            let mut ring: Vec<(f32, Vec3)> = cap
                .iter()
                .map(|&p| {
                    let d = p - centre;
                    (d.dot(piece.n).atan2(d.dot(along)), p)
                })
                .collect();
            ring.sort_by(|a, b| a.0.total_cmp(&b.0));
            ring.dedup_by(|a, b| a.1.distance(b.1) < 1e-5);
            if ring.len() >= 3 {
                faces.push(ring.into_iter().map(|(_, p)| p).collect());
            }
        }
    }
    if corners.is_empty() {
        for &p in faces.iter().flatten() {
            if corners.iter().all(|q| q.distance(p) > 1e-5) {
                corners.push(p);
            }
        }
    }
    let middle = corners.iter().copied().sum::<Vec3>() / corners.len() as f32;
    for corners in &faces {
        face(body, piece, corners, middle);
    }
    body.pieces
        .push(corners.iter().map(|p| p.to_array()).collect());
}

/// The flat convex polygon `corners` facing away from `middle`, its
/// texture laid as the skin's (`axcenity_mesh_edit::BLOCK_FACES`, a
/// picture's V running down it): on a face looking out, across and down;
/// on one looking up, across and out (in, looking down); on an end, to its
/// right seen from outside, and down.
fn face(body: &mut Body, piece: &Piece, corners: &[Vec3], middle: Vec3) {
    let centre = corners.iter().copied().sum::<Vec3>() / corners.len() as f32;
    let mut normal = (corners[1] - corners[0])
        .cross(corners[2] - corners[0])
        .normalize_or_zero();
    if normal == Vec3::ZERO {
        return;
    }
    let flipped = normal.dot(centre - middle) < 0.0;
    if flipped {
        normal = -normal;
    }
    let (out, rise, side) = (
        normal.dot(piece.n).abs(),
        normal.y.abs(),
        normal.dot(piece.u).abs(),
    );
    let uv = |p: Vec3| -> [f32; 2] {
        let (u, v) = if out >= rise && out >= side {
            (p.dot(piece.u), -p.y)
        } else if rise >= side {
            (p.dot(piece.u), p.dot(piece.n) * normal.y.signum())
        } else {
            (-p.dot(piece.n) * normal.dot(piece.u).signum(), -p.y)
        };
        [u / TILE_SIZE, v / TILE_SIZE]
    };
    let first = body.positions.len() as u32;
    for &p in corners {
        body.positions.push(p.to_array());
        body.normals.push(normal.to_array());
        body.uvs.push(uv(p));
    }
    for k in 1..corners.len() as u32 - 1 {
        let (b, c) = if flipped { (k + 1, k) } else { (k, k + 1) };
        body.indices.extend([first, first + b, first + c]);
    }
}

/// `body` (in the plan's space) as a block round its middle.
fn of_body(
    name: &'static str,
    mut body: Body,
    material: axcenity_core::Material,
    color: axcenity_core::Color3,
    variant: Option<String>,
) -> Option<Block> {
    if body.indices.is_empty() {
        return None;
    }
    let (low, high) = body.positions.iter().fold(
        (Vec3::splat(f32::MAX), Vec3::splat(f32::MIN)),
        |(low, high), &p| (low.min(p.into()), high.max(p.into())),
    );
    let center = (low + high) / 2.0;
    let around = |p: &mut [f32; 3]| *p = (Vec3::from(*p) - center).into();
    body.positions.iter_mut().for_each(around);
    body.pieces.iter_mut().flatten().for_each(around);
    Some(Block {
        name,
        center,
        rotation: glam::Quat::IDENTITY,
        size: (high - low).max(Vec3::splat(0.01)),
        look: Look::Swept(Arc::new(Swept {
            body,
            path: Vec::new(),
            closed: false,
            material,
            color,
            variant,
            transparency: 0.0,
            wire: None,
            dull: false,
        })),
    })
}

#[cfg(test)]
mod tests {
    use glam::Quat;

    use super::*;
    use crate::floor_plan::part;

    /// A skin piece 4 along and 2 up from (1, 0.2) on a face looking +Z
    /// at z 3, 0.16 thick.
    fn skin_piece() -> Block {
        Block {
            name: "Finish",
            center: Vec3::new(3.0, 1.2, 3.0 - 0.08),
            rotation: Quat::IDENTITY,
            size: Vec3::new(4.0, 2.0, 0.16),
            look: part(
                axcenity_core::Material::Wood,
                axcenity_core::Color3::new(1.0, 1.0, 1.0),
                0.0,
            )
            .with_variant(Some("assets/materials/finishes/Lap siding.material.json")),
        }
    }

    /// `blocks` (a relief's squares) as one, its points where they were.
    fn one(blocks: Vec<Block>) -> Option<Block> {
        let first = blocks.first()?;
        let mut body = Body::default();
        for block in &blocks {
            let Look::Swept(swept) = &block.look else {
                panic!("{:?}", block.look);
            };
            let base = body.positions.len() as u32;
            let at = |p: &[f32; 3]| (block.center + Vec3::from(*p)).to_array();
            body.positions.extend(swept.body.positions.iter().map(at));
            body.normals.extend(&swept.body.normals);
            body.uvs.extend(&swept.body.uvs);
            body.indices
                .extend(swept.body.indices.iter().map(|i| i + base));
            body.pieces.extend(
                swept
                    .body
                    .pieces
                    .iter()
                    .map(|piece| piece.iter().map(at).collect()),
            );
        }
        let Look::Swept(swept) = &first.look else {
            unreachable!()
        };
        Some(Block {
            center: Vec3::ZERO,
            look: Look::Swept(Arc::new(Swept {
                body,
                ..(**swept).clone()
            })),
            ..first.clone()
        })
    }

    fn body_of(block: &Block) -> (Vec<Vec3>, &Body) {
        let Look::Swept(swept) = &block.look else {
            panic!("{:?}", block.look);
        };
        let points = swept
            .body
            .positions
            .iter()
            .map(|&p| block.center + Vec3::from(p))
            .collect();
        (points, &swept.body)
    }

    #[test]
    fn lap_siding_courses_overlap_down_the_piece_and_stop_at_its_edges() {
        let piece = skin_piece();
        let relief = Finish::LapSiding.relief().unwrap();
        let block = one(relief_block(
            relief,
            std::slice::from_ref(&piece),
            &piece.look,
        ))
        .unwrap();
        assert_eq!(block.name, "Relief");
        let Look::Swept(swept) = &block.look else {
            unreachable!()
        };
        assert_eq!(
            swept.variant.as_deref(),
            Some("assets/materials/finishes/Lap siding.material.json")
        );
        let (points, body) = body_of(&block);
        // Courses' feet at 0.47, 0.97, 1.47 and 1.97 from 0.2 to 2.2, with
        // a cut one under the first and over the last: 5 prisms.
        assert_eq!(body.pieces.len(), 5);
        for p in &points {
            assert!(p.x >= 1.0 - 1e-4 && p.x <= 5.0 + 1e-4, "{p}");
            assert!(p.y >= 0.2 - 1e-4 && p.y <= 2.2 + 1e-4, "{p}");
            // On the skin's face (z 3), never more than a butt out.
            assert!(p.z >= 3.0 - 1e-4 && p.z <= 3.085 + 1e-4, "{p}");
        }
        // A course's foot stands out a butt; just under it, the course
        // below is thin.
        let out_at = |y: f32| {
            points
                .iter()
                .filter(|p| (p.y - y).abs() < 1e-3)
                .map(|p| p.z - 3.0)
                .fold(0.0, f32::max)
        };
        assert!((out_at(0.97) - 0.085).abs() < 1e-3);
        assert!((out_at(1.47) - 0.085).abs() < 1e-3);
        // Every triangle faces out of its prism, and its texture runs
        // across and down as the skin's does.
        assert_eq!(body.indices.len() % 3, 0);
        for (p, uv) in points.iter().zip(&body.uvs) {
            let front =
                (uv[0] - p.x / TILE_SIZE).abs() < 1e-4 && (uv[1] + p.y / TILE_SIZE).abs() < 1e-4;
            let other =
                (uv[0] - p.x / TILE_SIZE).abs() < 1e-4 || (uv[1] + p.y / TILE_SIZE).abs() < 1e-4;
            assert!(front || other, "{p} {uv:?}");
        }
        assert!(body.volume() > 0.0, "faces point out: {}", body.volume());
    }

    #[test]
    fn battens_and_ribs_run_up_the_wall_where_the_texture_draws_them() {
        let piece = skin_piece();
        for (finish, middle) in [
            (Finish::BoardAndBatten, 0.01),
            (Finish::MetalCladding, 0.25),
        ] {
            let block = one(relief_block(
                finish.relief().unwrap(),
                std::slice::from_ref(&piece),
                &piece.look,
            ))
            .unwrap();
            let (points, body) = body_of(&block);
            // Every 0.5 along the 4 units, each from the piece's foot to
            // its top.
            assert!(
                (8..=9).contains(&body.pieces.len()),
                "{finish:?} {}",
                body.pieces.len()
            );
            for corners in &body.pieces {
                let xs: Vec<f32> = corners.iter().map(|c| block.center.x + c[0]).collect();
                let mid = (xs.iter().copied().fold(f32::MAX, f32::min)
                    + xs.iter().copied().fold(f32::MIN, f32::max))
                    / 2.0;
                let off = (mid - middle).rem_euclid(0.5);
                // Whole strips sit on their places; cut ones at the
                // piece's ends move in.
                let whole = xs.iter().all(|&x| x > 1.0 + 1e-3 && x < 5.0 - 1e-3);
                assert!(
                    !whole || !(1e-3..=0.5 - 1e-3).contains(&off),
                    "{finish:?} {mid}"
                );
            }
            let tallest = points.iter().map(|p| p.y).fold(f32::MIN, f32::max);
            assert!((tallest - 2.2).abs() < 1e-4);
            assert!(body.volume() > 0.0);
        }
    }

    #[test]
    fn a_chair_rail_runs_along_at_the_wainscots_top_and_nothing_where_the_piece_is_lower() {
        let piece = Block {
            center: Vec3::new(3.0, 1.35, 2.92),
            size: Vec3::new(4.0, 2.3, 0.16),
            ..skin_piece()
        };
        let relief = Finish::Wainscoting.relief().unwrap();
        // The piece stops at 2.5, under the rail's top (2.6): the rail is
        // cut there.
        let block = one(relief_block(
            relief,
            std::slice::from_ref(&piece),
            &piece.look,
        ))
        .unwrap();
        let (points, _) = body_of(&block);
        assert!(
            points
                .iter()
                .all(|p| p.y >= 2.44 - 1e-4 && p.y <= 2.5 + 1e-4)
        );
        // A piece under a window, from the floor to 1.5, has none.
        let low = Block {
            center: Vec3::new(3.0, 0.75, 2.92),
            size: Vec3::new(4.0, 1.5, 0.16),
            ..piece.clone()
        };
        assert!(relief_block(relief, &[low], &piece.look).is_empty());
        // Finishes without depth have none.
        assert!(Finish::Stucco.relief().is_none());
        assert!(Finish::FloralWallpaper.relief().is_none());
    }

    #[test]
    fn each_relief_says_how_far_it_stands_out_of_its_skin() {
        let out = |finish: Finish| finish.relief().unwrap().out();
        assert_eq!(out(Finish::LapSiding), 0.085);
        assert_eq!(out(Finish::BoardAndBatten), 0.07);
        assert_eq!(out(Finish::MetalCladding), 0.06);
        assert_eq!(out(Finish::Brick), 0.03);
        assert_eq!(out(Finish::Fieldstone), 0.07);
        assert_eq!(out(Finish::Wainscoting), 0.085);
    }
}
