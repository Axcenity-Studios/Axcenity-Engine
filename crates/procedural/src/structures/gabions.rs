//! Gabions: an embankment's sides stepped in welded-wire baskets of stone,
//! as a road over a stream or soft ground has where its sides need to
//! stand steeper and stay put.
//!
//! Each course is a row of baskets 0.5 m high and 2 m long, set back up
//! the slope by as much as Apply's sides fall in that height (1 m on its 1
//! in [`SKIRT_RUN`] sides), so their front corners follow the slope and
//! each course's top is a 1 m tread. The baskets are 2 m deep, so each
//! rests half on the one below; the top course is 1 m deep, its top a
//! little under the road's edge, behind a strip of soil where the
//! barrier's posts stand. Courses go down until the ground stands over the
//! slope, as riprap's stone does (see [`super::causeway`]), each course's
//! baskets shifted half a basket along from the one below's.
//!
//! A basket is 76 mm welded mesh of 3.5 mm galvanized wire, dulled with
//! age ([`DULL_GALVANIZED_MATERIAL`]), with 8 mm wire framing its edges
//! and a diaphragm of mesh wire across its middle, packed with stone: the
//! debris generator's rocks, fist- to head-sized (160 to 320 mm) and
//! rounded, in riprap's photographed granite turned grey
//! ([`GABION_STONE_MATERIAL`]), packed against its faces so they rest on
//! each other, with smaller stones in the gaps, over
//! a core the grey of stone in shadow, so what shows between them reads
//! as depth. The stones and wire come
//! in sections along the road with simpler copies (fewer wires, simpler
//! stones), as riprap's stones do. A long run lays at most
//! [`MOST_STONES`]: past that every basket keeps the same share of its
//! stones, so no course is left bare.

use axcenity_core::{Color3, Material};
use axcenity_mesh_edit::profile::Body;
use glam::{DVec2, DVec3};

use super::causeway::{Laid, Section, add_stone, roll, slope_reach, stone_shapes};
use super::shapes::{Frame, add, frame_at, loft, member, rect, resample};
use super::{piece, put};
use crate::elevation::SKIRT_RUN;
use crate::paths::PathSettings;
use crate::road_props::DULL_GALVANIZED_MATERIAL;
use crate::roads::{Copied, Piece};

/// The material file a gabion's stones are drawn in: riprap's
/// photographed granite with its colour turned grey (the editor writes
/// it, `app/roads.rs`).
pub const GABION_STONE_MATERIAL: &str = "assets/materials/roadside/Gabion stone.material.json";

/// Metres to units (a unit is 0.35 m).
const M: f64 = 1.0 / 0.35;
/// A course's height, and its baskets' length along the road.
const COURSE: f64 = 0.5 * M;
const LONG: f64 = 2.0 * M;
/// Units of soil out from the road's edge before the top course's back.
const SOIL: f64 = 2.0;
/// Points across the soil's top; how far over the ground it lies (more
/// than a loft's roughness, 0.08), and the most it rises over the slope
/// to do so.
const SOIL_POINTS: usize = 4;
const SOIL_OVER: f64 = 0.12;
const SOIL_LIFT: f64 = 0.8;
/// Units the baskets sit into the slope under their front corners.
const SINK: f64 = 0.1;
/// The least slope (units out) worth stepping in baskets.
const SHORTEST: f64 = 2.0;
/// The mesh: wire this thick this far apart, and its edge frames' heavier
/// wire.
const WIRE: f64 = 0.0035 * M;
const MESH: f64 = 0.0762 * M;
const EDGE_WIRE: f64 = 0.008 * M;
/// The stones against the faces: their longest side (fist- to
/// head-sized), and how far apart their places are on a face: closer
/// than they're long, so they rest on each other.
const STONES: (f64, f64) = (0.16 * M, 0.32 * M);
const STONE_STEP: f64 = 0.16 * M;
/// The smaller stones filling the gaps between them on a basket's
/// upright faces, one where four places meet.
const FILLERS: (f64, f64) = (0.08 * M, 0.14 * M);
/// The most stones a road lays in baskets.
const MOST_STONES: usize = 80_000;
/// Units along the road a section of stones and wire covers (on one
/// side).
const SECTION: f64 = 20.0;

/// The core: the gaps between the stones and behind them, the grey of
/// stone in shadow, so the stones stand out with depth without black
/// holes between them. The stones' colour where the project has no
/// photograph for them, and the wire's without its material file.
const CORE: Color3 = Color3::new(0.17, 0.165, 0.155);
/// How far the core's open faces stand behind the mesh: about half a
/// stone, so the stones stand half out of the dark between them.
const CORE_INSET: f64 = 0.09 * M;
const STONE_COLOR: Color3 = Color3::new(0.5, 0.5, 0.48);
const WIRE_TINT: Color3 = Color3::new(0.5, 0.51, 0.52);
/// The soil strip at the top.
const SOIL_COLOR: Color3 = Color3::new(0.29, 0.22, 0.15);

/// One basket's place: on the side `sign`, from `from` to `to` along the
/// road, its front `front` units out from the road's edge (over the
/// slope's start), `deep` back from there, from `bottom` to `top` (units
/// over the road's line), `top_course` the highest.
#[derive(Clone, Copy)]
struct Basket {
    sign: f64,
    from: f64,
    to: f64,
    front: f64,
    deep: f64,
    bottom: f64,
    top: f64,
    /// Its faces left open to see: its tread's depth from the front (all
    /// of it in the top course), and whether each end (start, end) shows.
    tread: f64,
    ends: [bool; 2],
}

/// Stone and wire of a section, at each level of detail.
#[derive(Default)]
struct Sectioned {
    stones: Section,
    wire: Section,
}

/// Steps baskets down each side of the fill `run` (frames along the road,
/// in order) into `out` (their cores and the soil) and `copied` (their
/// stones and wire, in sections with simpler copies), each side from where
/// it starts sloping past its level `shelf` (units out, right then left).
pub(super) fn gabions(
    path: &PathSettings,
    shelf: [f64; 2],
    run: &[Frame],
    ground: &impl Fn(DVec2) -> Option<f64>,
    out: &mut Vec<Piece>,
    copied: &mut Vec<Copied>,
) {
    let span = f64::from(path.span());
    let edge = f64::from(path.ground_offset(path.span()));
    let run_per_up = f64::from(SKIRT_RUN);
    let setback = COURSE * run_per_up;
    let slope = |out_by: f64| edge - out_by / run_per_up;
    let mut sections: Vec<((u64, i64), Sectioned)> = Vec::new();
    // Every basket (with its course and section), to fill with stone once
    // all are known.
    let mut baskets: Vec<(Basket, usize, usize, std::ops::Range<usize>, f64)> = Vec::new();
    for (side, sign) in [1.0, -1.0].into_iter().enumerate() {
        // From where the side starts sloping, past any level shelf.
        let span = shelf[side].max(span);
        let reach = slope_reach(span, edge, run, ground, sign);
        let mut k = 0;
        while k < run.len() {
            if reach[k] < SHORTEST {
                k += 1;
                continue;
            }
            let start = k;
            while k < run.len() && reach[k] >= SHORTEST {
                k += 1;
            }
            if k - start < 2 {
                continue;
            }
            let frames = &run[start..k];
            let reach = &reach[start..k];
            let (first, last) = (frames[0].along, frames[frames.len() - 1].along);
            // How many courses step down to the reach at `along`.
            let courses_at = |along: f64| {
                let i = frames
                    .partition_point(|f| f.along < along)
                    .min(frames.len() - 1);
                let reach = reach[i];
                // Each course while its tread starts over the slope.
                ((reach - SOIL) / setback).ceil().max(1.0) as usize
            };
            // The soil strip at the top, from the road's edge to the top
            // course's back, leaning with the slope; its top read over the
            // ground every half unit across, so the ground's triangles
            // don't show through it in teeth.
            let soil: Vec<Vec<DVec2>> = frames
                .iter()
                .map(|frame| {
                    let mut top: Vec<DVec2> = (0..=SOIL_POINTS)
                        .map(|i| {
                            let out_by = 0.2 + (SOIL + 0.1) * i as f64 / SOIL_POINTS as f64;
                            let x = sign * (span + out_by);
                            let at = frame.point(x, 0.0);
                            let laid = slope(out_by) + 0.05;
                            let over = ground(DVec2::new(at.x, at.z))
                                .map_or(laid, |y| y - frame.at.y + SOIL_OVER);
                            DVec2::new(x, laid.max(over.min(laid + SOIL_LIFT)))
                        })
                        .collect();
                    // Round the outline: under, left to right, then the
                    // top back from right to left.
                    top.sort_by(|a, b| b.x.total_cmp(&a.x));
                    let (r, l) = (top[0], top[top.len() - 1]);
                    let mut outline = vec![
                        DVec2::new(l.x, (slope(sign * l.x - span) - 0.5).min(l.y - 0.6)),
                        DVec2::new(r.x, (slope(sign * r.x - span) - 0.5).min(r.y - 0.6)),
                    ];
                    outline.extend(top);
                    outline
                })
                .collect();
            put(
                out,
                piece(
                    "GabionSoil",
                    loft(frames, &soil, 0.08),
                    Material::Sand,
                    SOIL_COLOR,
                ),
            );
            let most = (0..frames.len())
                .map(|i| courses_at(frames[i].along))
                .max()
                .unwrap_or(1);
            for course in 0..most {
                let shift = if course % 2 == 1 { LONG / 2.0 } else { 0.0 };
                let front = SOIL + setback * (course as f64 + 1.0);
                let bottom = slope(front) - SINK;
                let deep = if course == 0 { setback } else { 2.0 * setback };
                let mut n = ((first - shift) / LONG).floor() as i64;
                // Whether the basket from `a` to `b` is in this course:
                // its middle's slope reaches this course, and it's on the
                // run.
                let here = |a: f64, b: f64| {
                    let (a, b) = (a.max(first), b.min(last));
                    b - a > LONG * 0.3 && courses_at((a + b) / 2.0) > course
                };
                while (n as f64) * LONG + shift < last {
                    let (a, b) = (n as f64 * LONG + shift, (n + 1) as f64 * LONG + shift);
                    n += 1;
                    if !here(a, b) {
                        continue;
                    }
                    let (a, b) = (a.max(first), b.min(last));
                    let basket = Basket {
                        sign,
                        from: a,
                        to: b,
                        front,
                        deep,
                        bottom,
                        top: bottom + COURSE,
                        tread: if course == 0 { setback } else { setback + 0.05 },
                        ends: [!here(a - LONG, a), !here(b, b + LONG)],
                    };
                    lay_core(span, frames, &basket, out);
                    let key = (
                        u64::from(sign < 0.0),
                        ((a + b) / 2.0 / SECTION).floor() as i64,
                    );
                    let at = match sections.iter().position(|(have, _)| *have == key) {
                        Some(at) => at,
                        None => {
                            sections.push((key, Sectioned::default()));
                            sections.len() - 1
                        }
                    };
                    let section = &mut sections[at].1;
                    lay_wire(span, frames, &basket, &mut section.wire);
                    baskets.push((basket, course, at, start..k, span));
                }
            }
        }
    }
    // The share of each basket's stones laid: all, unless the run would
    // lay more than the most.
    let wanted: usize = baskets.iter().map(|(basket, ..)| stone_spots(basket)).sum();
    let keep = (MOST_STONES as f64 / wanted.max(1) as f64).min(1.0);
    for (basket, course, at, frames, span) in &baskets {
        lay_stones(
            *span,
            &run[frames.clone()],
            basket,
            *course,
            keep,
            &mut sections[*at].1.stones,
        );
    }
    for (_, Sectioned { stones, wire }) in sections {
        let [near, middle, far] = stones;
        if !near.indices.is_empty() {
            copied.push(Copied {
                piece: Piece {
                    collides: false,
                    variant: GABION_STONE_MATERIAL.to_owned(),
                    ..piece("GabionStones", near, Material::Granite, STONE_COLOR)
                },
                lods: vec![middle, far],
            });
        }
        let [near, middle, far] = wire;
        if !near.indices.is_empty() {
            copied.push(Copied {
                piece: Piece {
                    collides: false,
                    variant: DULL_GALVANIZED_MATERIAL.to_owned(),
                    ..piece("GabionWire", near, Material::Metal, WIRE_TINT)
                },
                lods: vec![middle, far],
            });
        }
    }
}

/// The world point `out_by` units out from the road's edge (on
/// `basket`'s side) and `y` over the road's line, `along` the road.
fn world(span: f64, frames: &[Frame], sign: f64, along: f64, out_by: f64, y: f64) -> DVec3 {
    frame_at(frames, along).point(sign * (span + out_by), y)
}

/// Frames from `a` to `b` along `frames`, about a unit apart.
fn between(frames: &[Frame], a: f64, b: f64) -> Vec<Frame> {
    resample(frames, a, b, 1.0, &[])
}

/// A section across the road from `out0` to `out1` units out (on the side
/// `sign`) and `bottom` to `top`.
fn across(span: f64, sign: f64, out0: f64, out1: f64, bottom: f64, top: f64) -> Vec<DVec2> {
    let (x0, x1) = (sign * (span + out0), sign * (span + out1));
    rect(x0.min(x1), x0.max(x1), bottom, top)
}

/// The basket's core of packed stone, a little inside its wire.
fn lay_core(span: f64, frames: &[Frame], basket: &Basket, out: &mut Vec<Piece>) {
    let inset = CORE_INSET;
    let frames = between(frames, basket.from + 0.02, basket.to - 0.02);
    let section = across(
        span,
        basket.sign,
        basket.front - basket.deep,
        basket.front - inset,
        basket.bottom,
        basket.top - inset,
    );
    let sections = vec![section; frames.len()];
    put(
        out,
        piece(
            "Gabions",
            loft(&frames, &sections, 0.06),
            Material::Slate,
            CORE,
        ),
    );
}

/// A wire `thick` across along the road from `a` to `b`, `out_by` out and
/// `y` up.
#[allow(clippy::too_many_arguments)]
fn along_wire(
    span: f64,
    frames: &[Frame],
    sign: f64,
    a: f64,
    b: f64,
    out_by: f64,
    y: f64,
    thick: f64,
) -> Body {
    let frames = between(frames, a, b);
    let h = thick / 2.0;
    let section = across(span, sign, out_by - h, out_by + h, y - h, y + h);
    loft(&frames, &vec![section; frames.len()], 0.0)
}

/// The basket's welded mesh on its open faces (front, tread and open
/// ends), its heavier edges and diaphragm, into `wire` at each level:
/// every wire near, every other wire in the middle copy, and only the
/// heavier wire far away.
fn lay_wire(span: f64, frames: &[Frame], basket: &Basket, wire: &mut Section) {
    let Basket {
        sign,
        from,
        to,
        front,
        deep,
        bottom,
        top,
        tread,
        ends,
    } = *basket;
    let at = |along: f64, out_by: f64, y: f64| world(span, frames, sign, along, out_by, y);
    let back = front - deep;
    let tread_back = front - tread.min(deep);
    // Along the road: rows up the front, then back over the tread.
    let rows_up = (COURSE / MESH).round() as usize;
    for k in 1..rows_up {
        let y = bottom + COURSE * k as f64 / rows_up as f64;
        let body = along_wire(span, frames, sign, from, to, front, y, WIRE);
        put_level(wire, body, k % 2 == 0, false);
    }
    let rows_back = ((front - tread_back) / MESH).round().max(1.0) as usize;
    for k in 1..rows_back {
        let out_by = front - (front - tread_back) * k as f64 / rows_back as f64;
        let body = along_wire(span, frames, sign, from, to, out_by, top, WIRE);
        put_level(wire, body, k % 2 == 0, false);
    }
    // Across: up the front and back over the tread, every mesh along.
    let columns = ((to - from) / MESH).round().max(1.0) as usize;
    for k in 1..columns {
        let along = from + (to - from) * k as f64 / columns as f64;
        let (foot, lip, heel) = (
            at(along, front, bottom),
            at(along, front, top),
            at(along, tread_back, top),
        );
        let mut body = member(foot, lip, WIRE, WIRE);
        add(&mut body, member(lip, heel, WIRE, WIRE));
        put_level(wire, body, k % 2 == 0, false);
    }
    // The open ends' mesh, out from the back to the front.
    for (end, along) in [(ends[0], from), (ends[1], to)] {
        if !end {
            continue;
        }
        let reach = front - back;
        let columns = (reach / MESH).round().max(1.0) as usize;
        for k in 1..columns {
            let out_by = back + reach * k as f64 / columns as f64;
            let body = member(
                at(along, out_by, bottom),
                at(along, out_by, top),
                WIRE,
                WIRE,
            );
            put_level(wire, body, k % 2 == 0, false);
        }
        for k in 1..rows_up {
            let y = bottom + COURSE * k as f64 / rows_up as f64;
            let body = member(at(along, back, y), at(along, front, y), WIRE, WIRE);
            put_level(wire, body, k % 2 == 0, false);
        }
    }
    // The heavier wire round its open faces' edges and across its middle.
    let mut edges = along_wire(span, frames, sign, from, to, front, top, EDGE_WIRE);
    add(
        &mut edges,
        along_wire(span, frames, sign, from, to, front, bottom, EDGE_WIRE),
    );
    add(
        &mut edges,
        along_wire(span, frames, sign, from, to, back, top, EDGE_WIRE),
    );
    for along in [from, to] {
        let (foot, lip, heel) = (
            at(along, front, bottom),
            at(along, front, top),
            at(along, back, top),
        );
        add(&mut edges, member(foot, lip, EDGE_WIRE, EDGE_WIRE));
        add(&mut edges, member(lip, heel, EDGE_WIRE, EDGE_WIRE));
    }
    put_level(wire, edges, true, true);
    // The diaphragm across its middle, mesh wire like the rest.
    let middle = (from + to) / 2.0;
    let mut diaphragm = member(
        at(middle, front, bottom),
        at(middle, front, top),
        WIRE,
        WIRE,
    );
    add(
        &mut diaphragm,
        member(at(middle, front, top), at(middle, back, top), WIRE, WIRE),
    );
    put_level(wire, diaphragm, true, false);
}

/// Adds `body` to the near copy, to the middle one when `middle`, and to
/// the far one when `far`.
fn put_level(levels: &mut Section, body: Body, middle: bool, far: bool) {
    if far {
        add(&mut levels[2], body.clone());
    }
    if middle {
        add(&mut levels[1], body.clone());
    }
    add(&mut levels[0], body);
}

/// Lays stones against the basket's open faces (`course` down), each at
/// its levels, into `stones`. Returns how many.
/// Each face of `basket` that shows (its front, its tread, and each end
/// that shows): its size along it and up or across it.
fn faces_of(basket: &Basket) -> Vec<(Face, f64, f64)> {
    let tread_back = basket.front - basket.tread.min(basket.deep);
    let mut faces = vec![
        (Face::Front, basket.to - basket.from, COURSE),
        (
            Face::Tread,
            basket.to - basket.from,
            basket.front - tread_back,
        ),
    ];
    for (k, (at, way)) in [(basket.from, -1.0), (basket.to, 1.0)]
        .into_iter()
        .enumerate()
    {
        if basket.ends[k] {
            faces.push((Face::End(at, way), basket.deep, COURSE));
        }
    }
    faces
}

/// A face of a basket (see [`faces_of`]).
#[derive(Clone, Copy)]
enum Face {
    Front,
    Tread,
    /// An end, at that distance along, facing that way along the road.
    End(f64, f64),
}

/// The places on a face `width` by `height` stones are laid at: columns
/// and rows.
fn stone_grid(width: f64, height: f64) -> (i64, i64) {
    (
        (width / STONE_STEP).round().max(1.0) as i64,
        (height / STONE_STEP).round().max(1.0) as i64,
    )
}

/// How many stones `basket` holds, all laid.
fn stone_spots(basket: &Basket) -> usize {
    faces_of(basket)
        .iter()
        .map(|&(_, width, height)| {
            let (columns, rows) = stone_grid(width, height);
            (columns * rows + (columns - 1) * (rows - 1)) as usize
        })
        .sum()
}

/// Lays `basket`'s stones (`keep` of them, the same ones by a roll of
/// each place) into `stones`, returning how many.
fn lay_stones(
    span: f64,
    frames: &[Frame],
    basket: &Basket,
    course: usize,
    keep: f64,
    stones: &mut Section,
) -> usize {
    let shapes = stone_shapes();
    if shapes.is_empty() {
        return 0;
    }
    let Basket {
        sign,
        from,
        front,
        deep,
        bottom,
        top,
        ..
    } = *basket;
    let side = u64::from(sign < 0.0);
    let mut laid = 0;
    for (index, (face, width, height)) in faces_of(basket).into_iter().enumerate() {
        // The point and axes (u, v, out of it) at each place on it.
        let place = |u: f64, v: f64| -> (DVec3, [DVec3; 3]) {
            match face {
                Face::Front => {
                    let f = frame_at(frames, from + u);
                    let p = f.point(sign * (span + front), bottom + v);
                    (p, [f.way, DVec3::Y, f.right * sign])
                }
                Face::Tread => {
                    let f = frame_at(frames, from + u);
                    let p = f.point(sign * (span + front - v), top);
                    (p, [f.way, -f.right * sign, DVec3::Y])
                }
                Face::End(along, way) => {
                    let f = frame_at(frames, along);
                    let p = f.point(sign * (span + front - deep + u), bottom + v);
                    (p, [f.right * sign, DVec3::Y, f.way * way])
                }
            }
        };
        let (columns, rows) = stone_grid(width, height);
        let (du, dv) = (width / columns as f64, height / rows as f64);
        for i in 0..columns {
            for j in 0..rows {
                // A number for this place, the same every time.
                let i_key = (from / STONE_STEP).round() as i64 * 64 + i;
                let j_key = (course as i64 * 8 + index as i64) * 64 + j;
                let r = |k: u64| roll(side, i_key, j_key, k);
                if keep < 1.0 && r(11) > keep {
                    continue;
                }
                let grade = (r(1) + r(6)) / 2.0;
                let size = STONES.0 + (STONES.1 - STONES.0) * grade;
                let stagger = if j % 2 == 1 { 0.5 } else { 0.0 };
                // Kept half a stone in from the face's edges, so none
                // pokes out past the frame where two faces meet.
                let (edge_u, edge_v) = (
                    (0.5 * size).min(width / 2.0),
                    (0.5 * size).min(height / 2.0),
                );
                let u = ((i as f64 + 0.5 + stagger) * du + (r(2) - 0.5) * 0.3 * du)
                    .clamp(edge_u, width - edge_u);
                let v = ((j as f64 + 0.5) * dv + (r(3) - 0.5) * 0.3 * dv)
                    .clamp(edge_v, height - edge_v);
                let (p, [u_axis, v_axis, outward]) = place(u, v);
                // Flat side to the mesh: its thin way out of the face, its
                // outside just behind the wire.
                // Rounded quarry stone: deep enough to stand out of the
                // dark core between them, and full across the face (a
                // rock's narrow way widened) so neighbours touch.
                let stretch = DVec3::new(1.0, 0.6 + 0.2 * r(9), 1.15 + 0.25 * r(10));
                // (some a little further back, as packed stone lies)
                let half = 0.5 * size * stretch.y + 0.015 * M * r(12);
                let shape = &shapes[(r(4) * shapes.len() as f64) as usize % shapes.len()];
                let stone = Laid {
                    size,
                    stretch,
                    turn: r(5) * std::f64::consts::TAU,
                    at: p - outward * (half + WIRE),
                    axes: [u_axis, outward, v_axis],
                    shift: [r(7), r(8)],
                };
                for (body, level) in stones.iter_mut().zip(shape) {
                    add_stone(body, level, &stone);
                }
                laid += 1;
            }
        }
        // Smaller stones where four places meet, a little further back
        // (on a tread too: close up its gaps show as much as a face's).
        for i in 1..columns {
            for j in 1..rows {
                let i_key = (from / STONE_STEP).round() as i64 * 64 + i;
                let j_key = (course as i64 * 8 + index as i64) * 64 + j + 32;
                let r = |k: u64| roll(side, i_key, j_key, k);
                if keep < 1.0 && r(11) > keep {
                    continue;
                }
                let size = FILLERS.0 + (FILLERS.1 - FILLERS.0) * r(1);
                let (p, [u_axis, v_axis, outward]) = place(i as f64 * du, j as f64 * dv);
                let stretch = DVec3::new(1.0, 0.7 + 0.3 * r(9), 0.8 + 0.2 * r(10));
                let shape = &shapes[(r(4) * shapes.len() as f64) as usize % shapes.len()];
                let stone = Laid {
                    size,
                    stretch,
                    turn: r(5) * std::f64::consts::TAU,
                    at: p - outward * (0.5 * size * stretch.y + WIRE + 0.02 * M),
                    axes: [u_axis, outward, v_axis],
                    shift: [r(7), r(8)],
                };
                // (simpler shapes: they're small and half hidden)
                for (body, level) in stones.iter_mut().zip([&shape[1], &shape[2], &shape[2]]) {
                    add_stone(body, level, &stone);
                }
                laid += 1;
            }
        }
    }
    laid
}
