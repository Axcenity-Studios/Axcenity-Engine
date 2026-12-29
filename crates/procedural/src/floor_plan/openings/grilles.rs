//! Window grilles and leaded and stained glass (the building list's door
//! and window styles, group 6; Paul's 2026-12-25 list): how an opening's
//! glass is divided (`Grille`), and a stained light's pattern
//! (`StainedPattern`), each of our own drawing.
//!
//! A grid is the opening's panes with wooden bars between, as it always
//! was. Every other grille is a tiling of the light into cells, each the
//! light's rectangle cut by straight lines (so each is convex): a Prairie
//! light's narrow margin round a large middle, a Diamond light's wooden
//! diamonds, a Leaded light's small lead-came diamonds (quarries), and a
//! Stained light's coloured pieces. Its bars or cames are one solid, a
//! strip along each edge between two cells; a stained light's glass is a
//! solid for each colour of its pieces. Each is made in the frame its glass is in
//! (the wall's, a sash's, a door leaf's) and turned with it, so a sash
//! that opens or a leaf that swings takes its pattern with it.

use std::sync::Arc;

use axcenity_mesh_edit::profile::{Body, Edge};

use super::solids::{extruded, joined, leaf_solid};
use super::*;

/// How an opening's glass is divided (`Grille`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Grille {
    /// Its panes in rows and columns, wooden bars between (`PanesAcross`
    /// by `PanesUp`).
    #[default]
    Grid,
    /// A narrow margin of panes round one large middle one.
    Prairie,
    /// Wooden bars crossing in diamonds.
    Diamond,
    /// Small clear diamonds (quarries) held in lead cames.
    Leaded,
    /// Coloured pieces in lead cames, in its `StainedPattern`.
    Stained,
}

impl Grille {
    pub const ALL: [Grille; 5] = [
        Grille::Grid,
        Grille::Prairie,
        Grille::Diamond,
        Grille::Leaded,
        Grille::Stained,
    ];

    /// Its name, as `PlanGrille` has it.
    pub fn name(self) -> &'static str {
        match self {
            Grille::Grid => "Grid",
            Grille::Prairie => "Prairie",
            Grille::Diamond => "Diamond",
            Grille::Leaded => "Leaded",
            Grille::Stained => "Stained",
        }
    }

    /// Its name for people.
    pub fn label(self) -> &'static str {
        match self {
            Grille::Grid => "Grid",
            Grille::Prairie => "Prairie",
            Grille::Diamond => "Diamond",
            Grille::Leaded => "Leaded",
            Grille::Stained => "Stained glass",
        }
    }

    /// What it looks like, for its card's tooltip.
    pub fn tip(self) -> &'static str {
        match self {
            Grille::Grid => "Panes in rows and columns, as Panes across and Panes up say",
            Grille::Prairie => "A narrow margin of panes round one large pane",
            Grille::Diamond => "Wooden bars crossing in diamonds",
            Grille::Leaded => "Small clear diamonds held in lead",
            Grille::Stained => "Coloured glass held in lead, in a pattern",
        }
    }

    pub(crate) fn of(value: Option<&Value>) -> Grille {
        match value {
            Some(Value::EnumItem(item)) => Grille::ALL
                .into_iter()
                .find(|grille| grille.name() == item.item)
                .unwrap_or_default(),
            _ => Grille::default(),
        }
    }
}

/// A stained light's pattern (`StainedPattern`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum StainedPattern {
    /// A border of ruby and blue strips, amber corners, round pale
    /// rectangles.
    #[default]
    Border,
    /// Pale diamonds round an amber diamond ringed in ruby, blue at the
    /// edges.
    Lozenge,
    /// A gold half sun at its foot, its rays fanning out to a blue sky.
    Sunrise,
}

impl StainedPattern {
    pub const ALL: [StainedPattern; 3] = [
        StainedPattern::Border,
        StainedPattern::Lozenge,
        StainedPattern::Sunrise,
    ];

    /// Its name, as `PlanStainedPattern` has it.
    pub fn name(self) -> &'static str {
        match self {
            StainedPattern::Border => "Border",
            StainedPattern::Lozenge => "Lozenge",
            StainedPattern::Sunrise => "Sunrise",
        }
    }

    /// Its name for people.
    pub fn label(self) -> &'static str {
        self.name()
    }

    /// What it looks like, for its card's tooltip.
    pub fn tip(self) -> &'static str {
        match self {
            StainedPattern::Border => "Ruby and blue strips with amber corners round pale glass",
            StainedPattern::Lozenge => "An amber diamond ringed in ruby among pale diamonds",
            StainedPattern::Sunrise => "A gold half sun with rays fanning out to a blue sky",
        }
    }

    pub(crate) fn of(value: Option<&Value>) -> StainedPattern {
        match value {
            Some(Value::EnumItem(item)) => StainedPattern::ALL
                .into_iter()
                .find(|pattern| pattern.name() == item.item)
                .unwrap_or_default(),
            _ => StainedPattern::default(),
        }
    }
}

/// Units wide a wooden bar of a Prairie or Diamond light is.
const WOOD_BAR: f32 = 0.09;
/// Units wide and deep (across the light) a lead came is: about 3/8 in
/// wide, standing a little proud of the glass on each face.
const CAME: f32 = 0.035;
const CAME_DEPTH: f32 = GLASS + 0.03;
/// Units a Prairie light's margin is, at most a fifth of the light.
const PRAIRIE_MARGIN: f32 = 0.32;
/// Units across and up a Diamond light's diamonds aim to be.
const WOOD_DIAMOND: (f32, f32) = (0.75, 1.1);
/// Units across and up a leaded light's quarries aim to be: about 4 by
/// 6 in.
const QUARRY: (f32, f32) = (0.32, 0.48);
/// Units wide a Border light's border is, at most a quarter of the
/// light, and long its strips aim to be.
const BORDER: (f32, f32) = (0.28, 0.45);
/// Units across and up a Border light's middle pieces aim to be.
const BORDER_MIDDLE: (f32, f32) = (0.42, 0.56);
/// Units bars crossing at right angles stand apart in depth (on each
/// face), so their faces never lie in one plane.
const BAR_STEP: f32 = 0.006;
/// Rays a Sunrise light's sun has.
const RAYS: usize = 9;

/// A stained light's glass colours (sRGB): its pale cathedral glass and
/// the colours round it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum Tint {
    Pale,
    Amber,
    Ruby,
    Blue,
    Gold,
    Straw,
    Rose,
    Sky,
}

impl Tint {
    fn color(self) -> Color3 {
        match self {
            Tint::Pale => Color3::new(0.86, 0.9, 0.84),
            Tint::Amber => Color3::new(0.93, 0.58, 0.16),
            Tint::Ruby => Color3::new(0.62, 0.07, 0.12),
            Tint::Blue => Color3::new(0.14, 0.34, 0.86),
            Tint::Gold => Color3::new(0.98, 0.76, 0.22),
            Tint::Straw => Color3::new(0.97, 0.84, 0.42),
            Tint::Rose => Color3::new(0.82, 0.24, 0.34),
            Tint::Sky => Color3::new(0.3, 0.56, 0.92),
        }
    }
}

/// `a x + b y >= c` on the light (along, up).
#[derive(Clone, Copy, Debug)]
struct Side {
    a: f64,
    b: f64,
    c: f64,
}

impl Side {
    /// The side through `p` keeping the points `towards` of it.
    fn through(p: DVec2, towards: DVec2) -> Side {
        Side {
            a: towards.x,
            b: towards.y,
            c: towards.dot(p),
        }
    }

    /// Moved `by` units further in.
    fn inset(self, by: f64) -> Side {
        Side {
            c: self.c + by * self.a.hypot(self.b),
            ..self
        }
    }

    fn value(self, p: DVec2) -> f64 {
        self.a * p.x + self.b * p.y - self.c
    }
}

/// `polygon` (convex) cut to the part on `side`'s side of it.
fn clip(polygon: &[DVec2], side: Side) -> Vec<DVec2> {
    let mut out = Vec::new();
    for (i, &p) in polygon.iter().enumerate() {
        let q = polygon[(i + 1) % polygon.len()];
        let (vp, vq) = (side.value(p), side.value(q));
        if vp >= 0.0 {
            out.push(p);
        }
        if (vp >= 0.0) != (vq >= 0.0) {
            out.push(p + (q - p) * (vp / (vp - vq)));
        }
    }
    out
}

fn area(polygon: &[DVec2]) -> f64 {
    let n = polygon.len();
    (0..n)
        .map(|i| polygon[i].perp_dot(polygon[(i + 1) % n]))
        .sum::<f64>()
        / 2.0
}

/// One piece of a light: the sides that cut it out of the light, and its
/// colour if stained.
struct Cell {
    sides: Vec<Side>,
    tint: Tint,
}

/// The light `x` by `y` (along, up) cut by `sides` moved `by` in, its
/// edges moved in `edge` too: anticlockwise, or nothing if too small.
fn cut_out(x: (f64, f64), y: (f64, f64), sides: &[Side], by: f64, edge: f64) -> Vec<DVec2> {
    let mut polygon = vec![
        DVec2::new(x.0 + edge, y.0 + edge),
        DVec2::new(x.1 - edge, y.0 + edge),
        DVec2::new(x.1 - edge, y.1 - edge),
        DVec2::new(x.0 + edge, y.1 - edge),
    ];
    for &side in sides {
        if polygon.len() < 3 {
            break;
        }
        polygon = clip(&polygon, side.inset(by));
    }
    let polygon = tidied(polygon);
    if polygon.len() < 3 || area(&polygon) < 1e-4 {
        Vec::new()
    } else {
        polygon
    }
}

/// `polygon` without corners that repeat the one before or lie on the
/// line between their neighbours, as clipping leaves where a corner sits
/// on the cutting line (the extrusion refuses an outline with them, and
/// its piece of glass went missing).
fn tidied(mut polygon: Vec<DVec2>) -> Vec<DVec2> {
    loop {
        let n = polygon.len();
        if n < 3 {
            return polygon;
        }
        let at = (0..n).find(|&i| {
            let (before, p, after) = (polygon[(i + n - 1) % n], polygon[i], polygon[(i + 1) % n]);
            p.distance(before) < 1e-6 || (p - before).perp_dot(after - p).abs() < 1e-9
        });
        match at {
            Some(i) => {
                polygon.remove(i);
            }
            None => return polygon,
        }
    }
}

/// The four sides of the light `x` by `y`, keeping what's on it.
fn light_sides(x: (f64, f64), y: (f64, f64)) -> [Side; 4] {
    let [along, up] = [DVec2::X, DVec2::Y];
    let [a, b] = between(along, x.0, x.1);
    let [c, d] = between(up, y.0, y.1);
    [a, b, c, d]
}

/// How many cells of `aim` units fit along `span`, or `asked` if the
/// opening asks for more than one.
fn count(span: f64, aim: f32, asked: u32) -> u32 {
    let n = if asked > 1 {
        asked
    } else {
        (span / f64::from(aim)).round().max(1.0) as u32
    };
    n.min(40)
}

/// The sides between two lines: `along` (a unit-free direction) dot the
/// point between `from` and `to`.
fn between(along: DVec2, from: f64, to: f64) -> [Side; 2] {
    [
        Side {
            a: along.x,
            b: along.y,
            c: from,
        },
        Side {
            a: -along.x,
            b: -along.y,
            c: -to,
        },
    ]
}

/// A light's cells as `grille` and `pattern` cut it, `panes` across and
/// up asked for.
fn cells(
    grille: Grille,
    pattern: StainedPattern,
    x: (f64, f64),
    y: (f64, f64),
    panes: (u32, u32),
) -> Vec<Cell> {
    let (w, h) = (x.1 - x.0, y.1 - y.0);
    match (grille, pattern) {
        (Grille::Grid, _) => Vec::new(),
        (Grille::Prairie, _) => {
            let m = f64::from(PRAIRIE_MARGIN).min(w / 5.0).min(h / 5.0);
            rectangles(
                &[x.0, x.0 + m, x.1 - m, x.1],
                &[y.0, y.0 + m, y.1 - m, y.1],
                |_, _| Tint::Pale,
            )
        }
        (Grille::Diamond, _) => diamonds(x, y, panes, WOOD_DIAMOND, false, |_, _| Tint::Pale),
        (Grille::Leaded, _) => diamonds(x, y, panes, QUARRY, false, |_, _| Tint::Pale),
        (Grille::Stained, StainedPattern::Lozenge) => {
            diamonds(x, y, panes, QUARRY, true, |rings, whole| {
                if !whole {
                    Tint::Blue
                } else if rings < 0.75 {
                    Tint::Amber
                } else if rings < 1.75 {
                    Tint::Ruby
                } else {
                    Tint::Pale
                }
            })
        }
        (Grille::Stained, StainedPattern::Border) => {
            let b = f64::from(BORDER.0).min(w / 4.0).min(h / 4.0);
            let split = |from: f64, to: f64, aim: f32| {
                let n = count(to - from, aim, 1);
                (0..=n)
                    .map(|i| from + (to - from) * f64::from(i) / f64::from(n))
                    .collect::<Vec<_>>()
            };
            let mut xs = vec![x.0];
            xs.extend(split(x.0 + b, x.1 - b, BORDER_MIDDLE.0));
            xs.push(x.1);
            let mut ys = vec![y.0];
            ys.extend(split(y.0 + b, y.1 - b, BORDER_MIDDLE.1));
            ys.push(y.1);
            let (last_x, last_y) = (xs.len() - 2, ys.len() - 2);
            rectangles(&xs, &ys, |i, j| {
                let edge_x = i == 0 || i == last_x;
                let edge_y = j == 0 || j == last_y;
                match (edge_x, edge_y) {
                    (true, true) => Tint::Amber,
                    (true, false) if j % 2 == 0 => Tint::Ruby,
                    (true, false) => Tint::Blue,
                    (false, true) if i % 2 == 0 => Tint::Blue,
                    (false, true) => Tint::Ruby,
                    (false, false) => Tint::Pale,
                }
            })
        }
        (Grille::Stained, StainedPattern::Sunrise) => sunrise(x, y),
    }
}

/// The cells between `xs` and `ys` (each running from the light's one
/// edge to its other), coloured by `tint` (column, row).
fn rectangles(xs: &[f64], ys: &[f64], tint: impl Fn(usize, usize) -> Tint) -> Vec<Cell> {
    let mut cells = Vec::new();
    for (i, pair_x) in xs.windows(2).enumerate() {
        for (j, pair_y) in ys.windows(2).enumerate() {
            let mut sides = Vec::new();
            sides.extend(between(DVec2::X, pair_x[0], pair_x[1]));
            sides.extend(between(DVec2::Y, pair_y[0], pair_y[1]));
            cells.push(Cell {
                sides,
                tint: tint(i, j),
            });
        }
    }
    cells
}

/// Diamonds about `aim` across and up (or the panes asked for), their
/// points on the light's edges' middles and corners; coloured by `tint`
/// (how many rings out from the middle one a diamond is, and whether it's
/// whole rather than cut by the light's edge); with one in the middle of
/// the light if `centred`.
fn diamonds(
    x: (f64, f64),
    y: (f64, f64),
    panes: (u32, u32),
    aim: (f32, f32),
    centred: bool,
    tint: impl Fn(f64, bool) -> Tint,
) -> Vec<Cell> {
    let (w, h) = (x.1 - x.0, y.1 - y.0);
    let (mut nx, mut ny) = (count(w, aim.0, panes.0), count(h, aim.1, panes.1));
    // A diamond's middle is in the light's middle when it has an odd
    // number of diamonds across and an even number up.
    if centred {
        nx += 1 - nx % 2;
        ny += ny % 2;
    }
    let (dx, dy) = (w / f64::from(nx), h / f64::from(ny));
    // In the light's cells (s along, t up from its corner): lines of
    // s + t and of s - t whole.
    let rising = DVec2::new(1.0 / dx, 1.0 / dy);
    let falling = DVec2::new(1.0 / dx, -1.0 / dy);
    let corner = DVec2::new(x.0, y.0);
    let (nx, ny) = (i64::from(nx), i64::from(ny));
    let mut cells = Vec::new();
    for k in 0..nx + ny {
        for m in -ny..nx {
            let (k, m) = (k as f64, m as f64);
            let mut sides = Vec::new();
            sides.extend(between(
                rising,
                k + rising.dot(corner),
                k + 1.0 + rising.dot(corner),
            ));
            sides.extend(between(
                falling,
                m + falling.dot(corner),
                m + 1.0 + falling.dot(corner),
            ));
            let whole = cut_out(x, y, &sides, 0.0, 0.0);
            if whole.is_empty() {
                continue;
            }
            // Its middle, in cells from the light's.
            let (s, t) = ((k + m + 1.0) / 2.0, (k - m) / 2.0);
            let rings = (s - nx as f64 / 2.0).abs() + (t - ny as f64 / 2.0).abs();
            let full = area(&whole) > dx * dy / 2.0 * 0.98;
            cells.push(Cell {
                sides,
                tint: tint(rings, full),
            });
        }
    }
    cells
}

/// A half sun at the middle of the light's foot, its rays fanning out in
/// two rings to the light's edges.
fn sunrise(x: (f64, f64), y: (f64, f64)) -> Vec<Cell> {
    let (w, h) = (x.1 - x.0, y.1 - y.0);
    let o = DVec2::new((x.0 + x.1) / 2.0, y.0);
    let reach = (w / 2.0).min(h);
    let rings = [reach * 0.3, reach * 0.62, reach * 0.94];
    let step = std::f64::consts::PI / RAYS as f64;
    let ray = |i: usize| DVec2::from_angle(step * i as f64);
    // Inside (towards the sun) a ring's chord across ray `i`'s wedge.
    let chord = |i: usize, r: f64| {
        let middle = DVec2::from_angle(step * (i as f64 + 0.5));
        Side {
            a: -middle.x,
            b: -middle.y,
            c: -(middle.dot(o) + r * (step / 2.0).cos()),
        }
    };
    let outside = |side: Side| Side {
        a: -side.a,
        b: -side.b,
        c: -side.c,
    };
    let mut cells = vec![Cell {
        sides: (0..RAYS).map(|i| chord(i, rings[0])).collect(),
        tint: Tint::Gold,
    }];
    for i in 0..RAYS {
        let wedge = [
            Side::through(o, ray(i).perp()),
            Side::through(o, -ray(i + 1).perp()),
        ];
        let odd = i % 2 == 1;
        for (j, tint) in [
            (0, if odd { Tint::Amber } else { Tint::Straw }),
            (1, if odd { Tint::Rose } else { Tint::Straw }),
        ] {
            let mut sides = wedge.to_vec();
            sides.push(outside(chord(i, rings[j])));
            sides.push(chord(i, rings[j + 1]));
            cells.push(Cell { sides, tint });
        }
        let mut sides = wedge.to_vec();
        sides.push(outside(chord(i, rings[2])));
        cells.push(Cell {
            sides,
            tint: if odd { Tint::Blue } else { Tint::Sky },
        });
    }
    cells
}

/// The glass `x` by `y` (along and up `frame`) at `z` across it, divided
/// as `grille` (not a grid) and `pattern` say, `panes` across and up
/// asked for: its glass (one light, or a stained light's coloured
/// pieces), then its bars (`wood`) or cames.
#[allow(clippy::too_many_arguments)]
pub(super) fn patterned(
    frame: &Frame,
    (x, y): ((f32, f32), (f32, f32)),
    z: f32,
    panes: (u32, u32),
    (grille, pattern): (Grille, StainedPattern),
    (glass, wood): (&Look, &Look),
    out: &mut Vec<Block>,
) {
    let (x64, y64) = (
        (f64::from(x.0), f64::from(x.1)),
        (f64::from(y.0), f64::from(y.1)),
    );
    let cells = cells(grille, pattern, x64, y64, panes);
    let leaded = matches!(grille, Grille::Leaded | Grille::Stained);
    let (bar, depth) = if leaded {
        (CAME, CAME_DEPTH)
    } else {
        (WOOD_BAR, BAR_DEPTH)
    };
    if cells.is_empty() {
        out.extend(frame.block("Glass", x, y, (z - GLASS / 2.0, z + GLASS / 2.0), glass));
        return;
    }
    // Its glass: one light, or a leaded light's pieces, one solid for
    // each colour and shade of them (under the cames' middles, so no two
    // meet). Each piece is a little lighter or darker than the next, as
    // panes cut from different sheets are.
    if leaded {
        let mut looks: Vec<(Tint, usize)> = cells
            .iter()
            .enumerate()
            .map(|(i, cell)| (cell.tint, shade_of(i)))
            .collect();
        looks.sort();
        looks.dedup();
        for (tint, shade) in looks {
            let pieces = cells
                .iter()
                .enumerate()
                .filter(|&(i, cell)| cell.tint == tint && shade_of(i) == shade)
                .map(|(_, cell)| cut_out(x64, y64, &cell.sides, f64::from(bar) / 4.0, 0.0))
                .filter(|piece| !piece.is_empty())
                .filter_map(|piece| {
                    extruded(&piece, z - GLASS / 2.0, 1.0, GLASS, 0.0, Edge::Sharp)
                });
            let body = joined(pieces);
            let look = pane_look(grille, tint, shade, glass);
            out.extend(leaf_solid(frame, "Glass", body, &look));
        }
    } else {
        out.extend(frame.block("Glass", x, y, (z - GLASS / 2.0, z + GLASS / 2.0), glass));
    }
    // Its bars: a strip along each edge between two cells (the light's
    // own edges are its frame's), as one solid.
    let half = f64::from(bar) / 2.0;
    let on_edge = |p: DVec2, q: DVec2| {
        let near = |a: f64, b: f64| (a - b).abs() < 1e-4;
        (near(p.x, x64.0) && near(q.x, x64.0))
            || (near(p.x, x64.1) && near(q.x, x64.1))
            || (near(p.y, y64.0) && near(q.y, y64.0))
            || (near(p.y, y64.1) && near(q.y, y64.1))
    };
    // Edges on one line are joined into one bar, so no two bars along a
    // line overlap; bars crossing at an angle stand a hair apart in depth
    // by their direction, so no two faces lie in one plane.
    let mut lines: Vec<Line> = Vec::new();
    for cell in &cells {
        let polygon = cut_out(x64, y64, &cell.sides, 0.0, 0.0);
        for (i, &p) in polygon.iter().enumerate() {
            let q = polygon[(i + 1) % polygon.len()];
            if on_edge(p, q) || p.distance(q) < 1e-3 {
                continue;
            }
            let mut angle = (q - p).to_angle().rem_euclid(std::f64::consts::PI);
            if angle > std::f64::consts::PI - 1e-6 {
                angle = 0.0;
            }
            let along = DVec2::from_angle(angle);
            let offset = along.perp_dot(p);
            let (a, b) = (along.dot(p), along.dot(q));
            let key = ((angle * 1e4).round() as i64, (offset * 1e4).round() as i64);
            match lines.iter_mut().find(|(k, _)| *k == key) {
                Some((_, spans)) => spans.push((a.min(b), a.max(b))),
                None => lines.push((key, vec![(a.min(b), a.max(b))])),
            }
        }
    }
    let mut strips = Vec::new();
    for ((angle, offset), mut spans) in lines {
        let angle = angle as f64 / 1e4;
        let along = DVec2::from_angle(angle);
        let across = along.perp() * (offset as f64 / 1e4);
        spans.sort_by(|a, b| a.0.total_cmp(&b.0));
        let mut joined_spans: Vec<(f64, f64)> = Vec::new();
        for span in spans {
            match joined_spans.last_mut() {
                Some(last) if span.0 <= last.1 + 1e-4 => last.1 = last.1.max(span.1),
                _ => joined_spans.push(span),
            }
        }
        let proud = BAR_STEP * (angle / std::f64::consts::PI) as f32;
        for (from, to) in joined_spans {
            // Reaching half a bar past each end, so bars meet whole.
            let (p, q) = (across + along * (from - half), across + along * (to + half));
            let n = along.perp() * half;
            // Stopped at the light's edges: past them is its frame (a
            // door's stiles and rails, a sash's), which a bar mustn't
            // reach onto.
            let strip = light_sides(x64, y64).into_iter().fold(
                vec![p - n, q - n, q + n, p + n],
                |strip, side| {
                    if strip.len() < 3 {
                        strip
                    } else {
                        clip(&strip, side)
                    }
                },
            );
            if strip.len() < 3 || area(&strip) < 1e-6 {
                continue;
            }
            strips.extend(extruded(
                &strip,
                z - depth / 2.0 - proud,
                1.0,
                depth + proud * 2.0,
                0.0,
                Edge::Sharp,
            ));
        }
    }
    // A leaded light is bound by a came round its edges, inside it, so
    // its quarries and pieces end straight at the frame, not in points.
    // Across, the side cames stand a hair apart from the top and foot's,
    // as crossing cames do.
    if leaded {
        let (bar, x0, x1, y0, y1) = (f64::from(bar), x64.0, x64.1, y64.0, y64.1);
        let rectangle = |(a, b): (f64, f64), (c, d): (f64, f64)| {
            [
                DVec2::new(a, c),
                DVec2::new(b, c),
                DVec2::new(b, d),
                DVec2::new(a, d),
            ]
        };
        let borders = [
            (rectangle((x0, x1), (y0, y0 + bar)), 0.0),
            (rectangle((x0, x1), (y1 - bar, y1)), 0.0),
            (rectangle((x0, x0 + bar), (y0, y1)), BAR_STEP / 2.0),
            (rectangle((x1 - bar, x1), (y0, y1)), BAR_STEP / 2.0),
        ];
        for (outline, proud) in borders {
            strips.extend(extruded(
                &outline,
                z - depth / 2.0 - proud,
                1.0,
                depth + proud * 2.0,
                0.0,
                Edge::Sharp,
            ));
        }
    }
    let bars: Option<Body> = (!strips.is_empty()).then(|| joined(strips));
    let look = if leaded { lead() } else { wood.clone() };
    if let Some(mut block) = bars.and_then(|body| leaf_solid(frame, "Bar", body, &look)) {
        // Lead is dull: weathered, not the built-in metal's polish.
        if let Look::Swept(swept) = &mut block.look
            && leaded
            && let Some(swept) = Arc::get_mut(swept)
        {
            swept.dull = true;
        }
        out.push(block);
    }
}

/// A line of bars: its angle and its offset from the origin across it
/// (in ten-thousandths, so edges on one line find it), and the spans
/// along it of the edges on it.
type Line = ((i64, i64), Vec<(f64, f64)>);

/// A lead came's look: dull dark grey metal.
fn lead() -> Look {
    part(Material::Metal, Color3::new(0.2, 0.2, 0.21), 0.0)
}

/// How much lighter or darker each of a leaded light's three shades of
/// a colour is: stained pieces vary more than clear quarries.
const SHADES: [f32; 3] = [0.84, 1.0, 1.1];
const CLEAR_SHADES: [f32; 3] = [0.95, 1.0, 1.04];

/// The shade of a leaded light's `i`th piece: scattered, so neighbours
/// mostly differ.
fn shade_of(i: usize) -> usize {
    ((i as u32).wrapping_mul(2_654_435_761) >> 16) as usize % SHADES.len()
}

/// `color` times `by`, kept within 0 to 1.
fn shaded(color: Color3, by: f32) -> Color3 {
    let scale = |c: f32| (c * by).clamp(0.0, 1.0);
    Color3::new(scale(color.r), scale(color.g), scale(color.b))
}

/// A leaded piece's look, in its `shade`: a clear quarry or a stained
/// light's pale glass the opening's own glass (rolled and rippled,
/// `LEADED_GLASS`, unless it's frosted), its coloured glass deep
/// cathedral glass (`STAINED_GLASS`), streaked and clouded, which glows
/// with the light behind it but shows little of the view. Without the
/// material files (a project the editor hasn't written them into) each is
/// plain: the glass, or a smooth plastic its colour.
fn pane_look(grille: Grille, tint: Tint, shade: usize, glass: &Look) -> Look {
    match tint {
        Tint::Pale => match glass {
            Look::Part {
                material,
                color,
                transparency,
                ..
            } => {
                let base = if grille == Grille::Stained {
                    tint.color()
                } else {
                    *color
                };
                let look = part(*material, shaded(base, CLEAR_SHADES[shade]), *transparency);
                if *material == Material::Glass {
                    look.with_variant(Some(LEADED_GLASS))
                } else {
                    look
                }
            }
            _ => glass.clone(),
        },
        _ => part(
            Material::SmoothPlastic,
            shaded(tint.color(), SHADES[shade]),
            STAINED_TRANSPARENCY,
        )
        .with_variant(Some(STAINED_GLASS)),
    }
}

/// How see-through coloured cathedral glass is: a little, so the view
/// through it (untinted) doesn't wash out the colour the light brings.
const STAINED_TRANSPARENCY: f32 = 0.12;

/// The material file a leaded light's clear glass is drawn in: rolled
/// glass, gently rippled and a touch uneven (`assets/finishes/cathedral_glass_*`
/// on the glass's own colour). The editor writes it into the project.
pub const LEADED_GLASS: &str = "assets/materials/finishes/Leaded glass.material.json";

/// The material file a stained light's coloured glass is drawn in:
/// cathedral glass, streaked and clouded and rippled, which lets the light
/// behind it through in its colour. The editor writes it into the project.
pub const STAINED_GLASS: &str = "assets/materials/finishes/Stained glass.material.json";
