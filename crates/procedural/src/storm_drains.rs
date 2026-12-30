//! Storm drains down a curbed street (`docs/architecture/splines.md`,
//! Storm drains): combination inlets, where rain running down the gutter
//! drops into the sewer, as US towns set them in their curbs. Each is a
//! cast-iron curb box set into the curb in place of 950 mm of concrete,
//! with a long low opening (the throat) in its face under an overhanging
//! hood, and a cast-iron grate in front of it in the gutter.
//!
//! - **Where**: on a paved road with curbs and `StormDrains` on, each side
//!   of the road, at each end of a stretch of curb between two junctions
//!   that the curb runs down to or lies level at (just before its corner,
//!   so water is caught before it crosses the crosswalk), at any dip along
//!   it, and then often enough that no two are more than [`SPACING`]
//!   apart (about 90 m). None on a bridge, in a tunnel or on a ring with
//!   no roads joining it.
//! - **The curb box**: the curb's outline in rusty iron, standing 6 mm
//!   over the concrete either side, its hood overhanging the grate by
//!   25 mm, its face opened by a throat 110 mm tall over 840 mm between
//!   two cheeks (lower on a low curb; left out on a mountable one under
//!   about 90 mm), dark behind. Its top has a raised rim, NO DUMPING over
//!   DRAINS TO STREAM cast in bold raised letters (44 mm, strokes a fifth
//!   of that, so none break up at a distance) reading from the street, and
//!   a tread of square studs filling its ends.
//! - **The grate**: 950 mm along, filling the gutter pan out from the
//!   curb, its top following the pan's fall, 2.5 mm proud. Its plate is
//!   cast with six rows of eight slots with round ends (86 by 44 mm, the
//!   bars between about half as wide; short, so a bicycle wheel can't
//!   drop in), its bars open to the dark basin below, in a
//!   45 mm frame whose rim stands 3 mm over the plate, DRAINS TO STREAM
//!   cast into it on the lane side.
//! - **The iron**: its own maps (`assets/roads/hardware/make.py`
//!   `cast_iron`): rusty brown over dark iron, grimy, pitted, the grate's
//!   slots and sides darker ([`GRIMY_CAST_IRON_MATERIAL`]), and its tops,
//!   the box's rim, letters and tread worn lighter and smoother by tyres
//!   and feet, rust left in patches ([`WORN_CAST_IRON_MATERIAL`]). A thin
//!   dark joint of sealant and dirt, its width wandering from 3 to 9 mm,
//!   runs round it where it meets the asphalt, the pan and the curb, with
//!   a few patches of grit swept against the grate's lane side.
//!
//! The road leaves its curb (and gutter pan) out where each one is
//! ([`spans`]), so the opening is real. The curb box and the basin collide
//! as the curb did; the grate doesn't (the basin and road under it do).
//! About 12,900 triangles a drain.
//!
//! Laid by `roads.rs` (`make_road`). Sizes are real ones: a unit is
//! 0.35 m.

use axcenity_core::{Color3, Material};
use axcenity_mesh_edit::profile::{self, Body, Sweep};
use glam::{DVec2, DVec3};

use crate::elevation::Held;
use crate::junctions::{Cuts, right};
use crate::paths::{CURB_WIDTH, GUTTER, GUTTER_FALL, PathSettings, SURFACE_RISE, Surface};
use crate::road_props::{CAST_IRON_MATERIAL, GRIMY_CAST_IRON_MATERIAL, WORN_CAST_IRON_MATERIAL};
use crate::roads::{Piece, cut, height_along, kept, plan_along};
use crate::street_kit::stencil;

/// A unit in millimetres' terms: 1 mm is this many units.
const MM: f64 = 1.0 / 350.0;
/// Units between two drains along a curb at most (about 90 m).
pub(crate) const SPACING: f64 = 257.0;
/// How long the curb box and its grate are along the curb (950 mm), and
/// each cheek either side of the throat (55 mm).
pub(crate) const LENGTH: f64 = 950.0 * MM;
const CHEEK: f64 = 55.0 * MM;
/// How tall the throat is at most (110 mm) and how much iron the curb
/// keeps over it at least (40 mm).
const THROAT: f64 = 110.0 * MM;
const HOOD: f64 = 40.0 * MM;
/// The lowest throat worth opening (40 mm): on a lower curb, the drain is
/// its grate alone.
const LOWEST_THROAT: f64 = 40.0 * MM;
/// How far the box stands over the curb's top (6 mm), how far its hood
/// overhangs the grate (25 mm), and its top's chamfer (8 mm) and rim
/// (10 mm wide, 3 mm high).
const BOX_RISE: f64 = 6.0 * MM;
const OVERHANG: f64 = 25.0 * MM;
const BOX_CHAMFER: f64 = 8.0 * MM;
const RIM_WIDE: f64 = 10.0 * MM;
const RIM_HIGH: f64 = 3.0 * MM;
/// What its top says, in letters 44 mm tall standing 5 mm, their strokes
/// a fifth of that wide (bolder than a sign's, as cast letters are).
const WORDS: [&str; 2] = ["NO DUMPING", "DRAINS TO STREAM"];
const LETTERS: f64 = 44.0 * MM;
const LETTER_STROKE: f64 = 0.2;
/// The words cast into the grate's frame on its lane side, and their
/// height.
const FRAME_WORDS: &str = "DRAINS TO STREAM";
const FRAME_LETTERS: f64 = 28.0 * MM;
const LETTER_DEPTH: f64 = 5.0 * MM;
const FRAME_LETTER_DEPTH: f64 = 3.0 * MM;
/// The cast tread on the box's top beyond the words: square studs this
/// wide, this far apart and this high, filling each end.
const STUD: f64 = 10.0 * MM;
const STUD_PITCH: f64 = 22.0 * MM;
const STUD_HIGH: f64 = 3.0 * MM;
/// Units a drain keeps from the end of its stretch of curb (1.4 m): a
/// corner's curve, or its curb ramp, starts there. From an open end of
/// the road, more.
const FROM_CORNER: f64 = 4.0;
const FROM_OPEN_END: f64 = 8.0;
/// Units an end of a stretch may stand over the curb [`DIP_REACH`] in from
/// it and still drain: about level.
const LEVEL: f64 = 0.04;
/// A dip: lower by this much than the curb either side within
/// [`DIP_REACH`].
const DIP: f64 = 0.05;
const DIP_REACH: f64 = 20.0;
/// Units two drains on one curb keep apart at least (3.5 m).
const NEAREST: f64 = 10.0;
/// The grate, over the whole gutter pan: its frame (45 mm, its rim
/// standing 3 mm over the plate), its slots (rows across, columns along;
/// each 86 by 44 mm with round ends, the bars between about half as
/// wide) and how far its top stands over the pan (2.5 mm).
const FRAME: f64 = 45.0 * MM;
const FRAME_RISE: f64 = 3.0 * MM;
const ROWS: usize = 6;
const COLUMNS: usize = 8;
const SLOT_LONG: f64 = 86.0 * MM;
const SLOT_WIDE: f64 = 44.0 * MM;
const RISE: f64 = 2.5 * MM;
/// How far under the pan the basin's dark floor lies, as seen through
/// the slots (5 mm): just above the ground Apply lays under the pan
/// (`paths::UNDER_PAN`, well under its foot, though between the
/// terrain's samples it reaches up towards the road's). At the
/// bars' full depth (60 mm) the ground stood over it and showed through
/// the grate as grass or dirt (2026-12-29). The terrain can't be cut, so
/// the dark is brought up to it instead.
const SEEN_FLOOR: f64 = 5.0 * MM;
/// How far down a slot's walls catch the light before the dark.
const LIT_WALL: f64 = 18.0 * MM;
/// The dark joint of sealant and dirt round the iron where it meets the
/// asphalt, the pan and the curb: between these wide, varying along it,
/// and how far over them; the dirt caught against the grate's lane edge
/// lies a little lower, in patches at most this far across.
const JOINT: f64 = 9.0 * MM;
const JOINT_THIN: f64 = 3.0 * MM;
const JOINT_RISE: f64 = 0.7 * MM;
const DIRT_RISE: f64 = 0.4 * MM;
const DIRT: f64 = 40.0 * MM;
/// Corners round a slot (with four more where its cell's corners point).
const SLOT_SIDES: usize = 16;
/// The back wall of the throat: how thick (it stands at the curb's back).
const BACK_WALL: f64 = 20.0 * MM;
/// How far under the ground the drain's blocks reach.
const BURY: f64 = 0.8;
/// Cast iron ([`CAST_IRON_MATERIAL`] and the rest; these colours are for
/// a project without their files): the curb box rusted brown, the
/// grate's grimy sides, the tops worn lighter by tyres and feet, the dark
/// drop and the joint round it all.
const BOX_IRON: Color3 = Color3::new(0.3, 0.19, 0.12);
const GRIME: Color3 = Color3::new(0.12, 0.08, 0.055);
const WORN: Color3 = Color3::new(0.42, 0.3, 0.21);
const DARK: Color3 = Color3::new(0.018, 0.016, 0.014);
const JOINT_COLOR: Color3 = Color3::new(0.07, 0.064, 0.056);
const DIRT_COLOR: Color3 = Color3::new(0.16, 0.135, 0.105);
/// Units one copy of the cast iron's maps covers.
const TILE: f64 = 4.0;

/// One drain: units along the road's line (its middle) and which side,
/// 0 right of the line, 1 left (as the road's curbs).
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Drain {
    pub along: f64,
    pub side: usize,
}

/// Where along `line` (as laid, `closed` round to its first point again)
/// `path` has storm drains, in order along it, right side first. See the
/// module for the rules; `held` is what holds up each of `line`'s points.
#[cfg(test)]
pub(crate) fn places(
    path: &PathSettings,
    line: &[DVec3],
    closed: bool,
    cuts: &Cuts,
    held: &[Held],
) -> Vec<Drain> {
    places_clear_of(path, line, closed, cuts, held, &Default::default())
}

/// [`places`], kept off the stretches of curb `ramps` take (right side,
/// then left), as off a corner: a drain stands back from a crosswalk's
/// ramp as from a corner, not under the people crossing.
pub(crate) fn places_clear_of(
    path: &PathSettings,
    line: &[DVec3],
    closed: bool,
    cuts: &Cuts,
    held: &[Held],
    ramps: &[Vec<(f64, f64)>; 2],
) -> Vec<Drain> {
    if !path.storm_drains
        || !path.curbs
        || closed
        || matches!(path.surface, Surface::None | Surface::Planks)
        || f64::from(path.width) / 2.0 <= f64::from(GUTTER)
    {
        return Vec::new();
    }
    let walked: Vec<f64> = std::iter::once(0.0)
        .chain(line.windows(2).scan(0.0, |total, pair| {
            *total += DVec2::new(pair[1].x - pair[0].x, pair[1].z - pair[0].z).length();
            Some(*total)
        }))
        .collect();
    let length = walked.last().copied().unwrap_or(0.0);
    let on_ground = |along: f64| {
        let i = walked.partition_point(|&w| w < along).min(walked.len() - 1);
        [i, i.saturating_sub(1)]
            .iter()
            .all(|&k| held.get(k).is_none_or(Held::on_ground))
    };
    let height = |along: f64| height_along(line, along);
    let mut out = Vec::new();
    for (side, ramps) in ramps.iter().enumerate() {
        for (from, to) in kept(length, &[&cuts.kerb[side], ramps]) {
            let first = from
                + LENGTH / 2.0
                + if from <= 0.0 {
                    FROM_OPEN_END
                } else {
                    FROM_CORNER
                };
            let last = to
                - LENGTH / 2.0
                - if to >= length {
                    FROM_OPEN_END
                } else {
                    FROM_CORNER
                };
            if last < first {
                continue;
            }
            // An end drains when the curb runs down to it, or lies about
            // level there.
            let mut spots = Vec::new();
            if height(first) <= height(first + DIP_REACH) + LEVEL {
                spots.push(first);
            }
            if last - first > NEAREST && height(last) <= height(last - DIP_REACH) + LEVEL {
                spots.push(last);
            }
            spots.extend(dips(first, last, height));
            spots.sort_by(f64::total_cmp);
            spots.dedup_by(|a, b| (*a - *b).abs() < NEAREST);
            spots = filled(first, last, &spots);
            out.extend(
                spots
                    .into_iter()
                    .filter(|&along| {
                        on_ground(along - LENGTH / 2.0) && on_ground(along + LENGTH / 2.0)
                    })
                    .filter(|&along| {
                        cuts.crossings.iter().chain(&cuts.tracks).all(|&(a, b)| {
                            along + LENGTH / 2.0 < a.min(b) - 1.0
                                || along - LENGTH / 2.0 > a.max(b) + 1.0
                        })
                    })
                    .map(|along| Drain { along, side }),
            );
        }
    }
    out
}

/// The dips between `first` and `last` along a curb whose height is
/// `height`: each lowest point lower than the curb [`DIP_REACH`] either
/// side of it by [`DIP`].
fn dips(first: f64, last: f64, height: impl Fn(f64) -> f64) -> Vec<f64> {
    const STEP: f64 = 2.0;
    let mut out = Vec::new();
    let mut at = first + DIP_REACH;
    while at <= last - DIP_REACH {
        let here = height(at);
        let lowest_near = (1..=(DIP_REACH / STEP) as i32)
            .flat_map(|k| [at - f64::from(k) * STEP, at + f64::from(k) * STEP])
            .all(|other| height(other) >= here);
        if lowest_near
            && height(at - DIP_REACH) - here >= DIP
            && height(at + DIP_REACH) - here >= DIP
        {
            out.push(at);
            at += DIP_REACH;
        }
        at += STEP;
    }
    out
}

/// `spots` (in order, between `first` and `last`) with more added evenly
/// wherever two, or `first` or `last` and the nearest, are more than
/// [`SPACING`] apart.
fn filled(first: f64, last: f64, spots: &[f64]) -> Vec<f64> {
    let mut out = Vec::new();
    let mut previous = first;
    let stops = spots.iter().map(|&s| (s, true)).chain([(last, false)]);
    for (next, is_drain) in stops {
        let gap = next - previous;
        let added = ((gap / SPACING).ceil() as usize).saturating_sub(1);
        for k in 1..=added {
            out.push(previous + gap * k as f64 / (added + 1) as f64);
        }
        if is_drain {
            out.push(next);
        }
        previous = next;
    }
    out
}

/// The stretches (from, to) of each side's curb, right then left, that the
/// drains `drains` take the place of.
pub(crate) fn spans(drains: &[Drain]) -> [Vec<(f64, f64)>; 2] {
    let mut out: [Vec<(f64, f64)>; 2] = Default::default();
    for drain in drains {
        out[drain.side].push((drain.along - LENGTH / 2.0, drain.along + LENGTH / 2.0));
    }
    out
}

/// The drains' looks: the curb boxes' rusty iron, the grates' rusty sides
/// and worn tops, and the dark drop.
#[derive(Default)]
struct Bodies {
    boxes: Body,
    box_tops: Body,
    grime: Body,
    worn: Body,
    dark: Body,
    joints: Body,
    dirt: Body,
}

/// The storm drains `drains` along `line` (open, as laid) of `path`: the
/// curb boxes ("StormDrainCurbBoxes") and their worn rims, letters and
/// tread ("StormDrainBoxTops"), the grates' sides ("StormDrains") and
/// worn tops ("StormDrainTops"), the dark throats and basins
/// ("StormDrainThroats"), the joint round them ("StormDrainJoints") and
/// the dirt against them ("StormDrainDirt").
pub(crate) fn pieces(path: &PathSettings, line: &[DVec3], drains: &[Drain]) -> Vec<Piece> {
    let mut bodies = Bodies::default();
    for drain in drains {
        drain_bodies(&mut bodies, path, line, *drain);
    }
    let Bodies {
        boxes,
        box_tops,
        grime,
        worn,
        dark,
        joints,
        dirt,
    } = bodies;
    [
        (
            "StormDrainCurbBoxes",
            boxes,
            BOX_IRON,
            CAST_IRON_MATERIAL,
            true,
        ),
        (
            "StormDrainBoxTops",
            box_tops,
            WORN,
            WORN_CAST_IRON_MATERIAL,
            false,
        ),
        ("StormDrains", grime, GRIME, GRIMY_CAST_IRON_MATERIAL, false),
        ("StormDrainTops", worn, WORN, WORN_CAST_IRON_MATERIAL, false),
        ("StormDrainThroats", dark, DARK, "", true),
        ("StormDrainJoints", joints, JOINT_COLOR, "", false),
        ("StormDrainDirt", dirt, DIRT_COLOR, "", false),
    ]
    .into_iter()
    .filter(|(_, body, ..)| !body.indices.is_empty())
    .map(|(name, body, color, variant, collides)| Piece {
        name,
        body,
        // Without its file, iron this rusty reads as stone, not metal.
        material: Material::Concrete,
        color,
        variant: variant.to_owned(),
        collides,
        shadow: collides,
        retroreflection: 0.0,
    })
    .collect()
}

/// A drain's cross-section across the road, units out from the line (to
/// its side) and over it.
struct Section {
    /// The curb's face and back, the gutter pan's lip, and the grate's
    /// outer edge (the lip: the grate fills the pan).
    face: f64,
    back: f64,
    lip: f64,
    outer: f64,
    /// The road's surface, the pan's foot at the curb (the flow line),
    /// the basin's floor, the box's top and the throat's top (or `None`
    /// on a curb too low for one).
    top: f64,
    flow: f64,
    floor: f64,
    box_top: f64,
    throat_top: Option<f64>,
}

impl Section {
    fn of(path: &PathSettings) -> Self {
        let face = f64::from(path.width) / 2.0;
        let gutter = f64::from(GUTTER).min(face);
        let top = f64::from(SURFACE_RISE);
        let flow = top - f64::from(GUTTER_FALL);
        let box_top = top + f64::from(path.curb_height) + BOX_RISE;
        let throat = THROAT.min(box_top - BOX_CHAMFER - HOOD - flow);
        Self {
            face,
            back: face + f64::from(CURB_WIDTH),
            lip: face - gutter,
            outer: face - gutter,
            top,
            flow,
            floor: flow - SEEN_FLOOR,
            box_top,
            throat_top: (throat >= LOWEST_THROAT).then_some(flow + throat),
        }
    }

    /// The road's top `x` out: the surface, or the pan falling to the
    /// curb.
    fn ground(&self, x: f64) -> f64 {
        if x <= self.lip {
            self.top
        } else {
            self.top + (self.flow - self.top) * ((x - self.lip) / (self.face - self.lip)).min(1.0)
        }
    }

    /// The basin's dark floor `x` out, as seen through the grate: just
    /// under the pan, following its fall (the ground Apply lays under the
    /// pan's road side reaches up towards the road's, which a level floor
    /// at the flow line stood under).
    fn floor_at(&self, x: f64) -> f64 {
        self.ground(x) - SEEN_FLOOR
    }

    /// The grate's top `x` out.
    fn plate(&self, x: f64) -> f64 {
        self.ground(x) + RISE
    }

    /// The grate's frame's top `x` out: its rim over the plate.
    fn rim(&self, x: f64) -> f64 {
        self.plate(x) + FRAME_RISE
    }
}

/// Where along the road's line a drain's point is.
struct Place<'a> {
    line: &'a [DVec3],
    sign: f64,
}

impl Place<'_> {
    /// The point `along` the line, `x` out to the drain's side and `y`
    /// over the line there.
    fn at(&self, along: f64, x: f64, y: f64) -> DVec3 {
        let (point, way) = plan_along(self.line, along).unwrap_or((DVec2::ZERO, DVec2::X));
        let p = point + right(way) * (x * self.sign);
        DVec3::new(p.x, height_along(self.line, along) + y, p.y)
    }
}

/// The curb box, grate and basin of one drain.
fn drain_bodies(bodies: &mut Bodies, path: &PathSettings, line: &[DVec3], drain: Drain) {
    let flip = drain.side == 1;
    let how = Sweep {
        flip,
        tile: TILE,
        ..Sweep::default()
    };
    let s = Section::of(path);
    let (start, end) = (drain.along - LENGTH / 2.0, drain.along + LENGTH / 2.0);
    let sweep = |body: &mut Body, outline: &[DVec2], from: f64, to: f64| {
        let run = cut(line, from, to);
        if run.len() >= 2
            && let Ok(part) = profile::sweep(outline, &run, &how)
        {
            add(body, part);
        }
    };
    let front = s.face - OVERHANG;
    // The hood's outline from `low` up: the box's top with its chamfer
    // over the grate.
    let hood = |low: f64| {
        vec![
            DVec2::new(front, low),
            DVec2::new(s.back, low),
            DVec2::new(s.back, s.box_top),
            DVec2::new(front + BOX_CHAMFER, s.box_top),
            DVec2::new(front, s.box_top - BOX_CHAMFER),
        ]
    };
    let foot = s.flow + RISE;
    let below = rectangle(s.face, s.back, -BURY, foot);
    if let Some(throat_top) = s.throat_top {
        for (from, to) in [(start, start + CHEEK), (end - CHEEK, end)] {
            sweep(&mut bodies.boxes, &below, from, to);
            sweep(&mut bodies.boxes, &hood(foot), from, to);
        }
        sweep(
            &mut bodies.boxes,
            &hood(throat_top),
            start + CHEEK,
            end - CHEEK,
        );
        // The throat's back wall, at the curb's back.
        let wall = rectangle(s.back - BACK_WALL, s.back, s.floor, throat_top);
        sweep(&mut bodies.dark, &wall, start + CHEEK, end - CHEEK);
    } else {
        sweep(&mut bodies.boxes, &below, start, end);
        sweep(&mut bodies.boxes, &hood(foot), start, end);
    }
    // Its top's raised rim, round the edge, worn bright.
    let rim_top = s.box_top + RIM_HIGH;
    let (inner, outer) = (front + BOX_CHAMFER, s.back);
    sweep(
        &mut bodies.box_tops,
        &rectangle(inner, inner + RIM_WIDE, s.box_top - MM, rim_top),
        start,
        end,
    );
    sweep(
        &mut bodies.box_tops,
        &rectangle(outer - RIM_WIDE, outer, s.box_top - MM, rim_top),
        start,
        end,
    );
    for (from, to) in [(start, start + RIM_WIDE), (end - RIM_WIDE, end)] {
        sweep(
            &mut bodies.box_tops,
            &rectangle(inner, outer, s.box_top - MM, rim_top),
            from,
            to,
        );
    }
    let place = Place {
        line,
        sign: if flip { -1.0 } else { 1.0 },
    };
    let words_long = WORDS
        .iter()
        .map(|line| stencil::text_length(line) * LETTERS)
        .fold(0.0, f64::max);
    for panel in [
        (
            start + RIM_WIDE,
            drain.along - words_long / 2.0 - 2.0 * STUD_PITCH,
        ),
        (
            drain.along + words_long / 2.0 + 2.0 * STUD_PITCH,
            end - RIM_WIDE,
        ),
    ] {
        tread(
            &mut bodies.box_tops,
            &place,
            panel,
            (inner + RIM_WIDE, outer - RIM_WIDE),
            s.box_top,
        );
    }
    words(
        &mut bodies.box_tops,
        &place,
        drain.along,
        (inner + outer) / 2.0,
        s.box_top,
        &WORDS,
        LETTERS,
        LETTER_DEPTH,
    );
    // The basin under the grate and the throat, its top the dark floor
    // seen through them.
    sweep(
        &mut bodies.dark,
        &[
            DVec2::new(s.outer, -BURY),
            DVec2::new(s.back, -BURY),
            DVec2::new(s.back, s.floor),
            DVec2::new(s.face, s.floor),
            DVec2::new(s.outer, s.floor_at(s.outer)),
        ],
        start,
        end,
    );
    grate(bodies, &place, &s, (start, end));
    // Cast into the frame's band on the lane side.
    words(
        &mut bodies.worn,
        &place,
        drain.along,
        s.outer + FRAME / 2.0,
        s.rim(s.outer),
        &[FRAME_WORDS],
        FRAME_LETTERS,
        FRAME_LETTER_DEPTH,
    );
    joints(bodies, &place, &s, (start, end), drain.along);
}

/// The dark joint round a drain from `start` to `end` along: on the
/// asphalt along the grate's lane edge, on the pan and the curb's top
/// past each end, its width wandering; and patches of dirt against the
/// grate's lane edge. `seed` makes each drain's its own.
fn joints(bodies: &mut Bodies, place: &Place, s: &Section, (start, end): (f64, f64), seed: f64) {
    let width = |k: usize| JOINT_THIN + (JOINT - JOINT_THIN) * wobble(seed, k);
    let steps = 4 * COLUMNS;
    let along = |k: usize| start - JOINT + (end - start + 2.0 * JOINT) * k as f64 / steps as f64;
    let road = |a: f64, x: f64| place.at(a, x, s.top + JOINT_RISE);
    for k in 0..steps {
        let (p, q) = (along(k), along(k + 1));
        flat(
            &mut bodies.joints,
            [
                road(p, s.outer - width(k)),
                road(q, s.outer - width(k + 1)),
                road(q, s.outer),
                road(p, s.outer),
            ],
        );
    }
    let curb_top = s.box_top - BOX_RISE + JOINT_RISE;
    for (end_at, out) in [(start, -1.0), (end, 1.0)] {
        // Across the pan and the curb's top, in strips so it follows the
        // pan's fall: from the iron out by a width that wanders across.
        let across = [s.outer, (s.outer + s.face) / 2.0, s.face, s.back];
        let base = if out < 0.0 { 100 } else { 200 };
        let wide = |k: usize| end_at + out * width(base + k);
        for (k, pair) in across.windows(2).enumerate() {
            let y = |x: f64| {
                if x > s.face + MM {
                    curb_top
                } else {
                    s.ground(x) + JOINT_RISE
                }
            };
            let (x0, x1) = (pair[0], pair[1]);
            let (x0_in, x1_in) = if k == 2 { (x0 + MM, x1) } else { (x0, x1) };
            flat(
                &mut bodies.joints,
                [
                    place.at(end_at, x0_in, y(x0_in)),
                    place.at(wide(k), x0_in, y(x0_in)),
                    place.at(wide(k + 1), x1_in, y(x1_in)),
                    place.at(end_at, x1_in, y(x1_in)),
                ],
            );
        }
    }
    // A few patches of grit swept against the frame's lane side.
    let patches = 2 + (wobble(seed, 300) * 3.0) as usize;
    for n in 0..patches {
        let middle = start + (end - start) * wobble(seed, 310 + n);
        let reach = DIRT * (0.4 + 0.6 * wobble(seed, 320 + n));
        const SIDES: usize = 9;
        let centre = place.at(middle, s.outer, s.top + DIRT_RISE);
        let ring: Vec<DVec3> = (0..=SIDES)
            .map(|i| {
                // Half a ring out over the asphalt; its other half lies
                // under the frame.
                let turn = std::f64::consts::PI * i as f64 / SIDES as f64;
                let r = reach * (0.55 + 0.45 * wobble(seed, 400 + 16 * n + i));
                let a = middle + r * 1.6 * turn.cos();
                let x = s.outer - r * turn.sin() + MM;
                place.at(a, x, s.top + DIRT_RISE)
            })
            .collect();
        for pair in ring.windows(2) {
            triangle(&mut bodies.dirt, [centre, pair[0], pair[1]], DVec3::Y);
        }
    }
}

/// A number from 0 to 1 that looks random, the same for the same `seed`
/// and `k`.
fn wobble(seed: f64, k: usize) -> f64 {
    let v = (seed * 12.9898 + k as f64 * 78.233).sin() * 43_758.545_3;
    v - v.floor()
}

/// Studs in rows filling `from` to `to` along and `inner` to `outer`
/// out, standing on `top`: the cast tread of the curb box's ends. They
/// add no collision.
fn tread(
    body: &mut Body,
    place: &Place,
    (from, to): (f64, f64),
    (inner, outer): (f64, f64),
    top: f64,
) {
    let count = |long: f64| ((long - STUD) / STUD_PITCH).floor().max(-1.0) as i64 + 1;
    let (along, across) = (count(to - from), count(outer - inner));
    if along < 1 || across < 1 {
        return;
    }
    // Centred in the panel.
    let first = |a: f64, b: f64, n: i64| (a + b) / 2.0 - STUD_PITCH * (n - 1) as f64 / 2.0;
    let (a0, x0) = (first(from, to, along), first(inner, outer, across));
    for i in 0..along {
        for j in 0..across {
            let (a, x) = (a0 + STUD_PITCH * i as f64, x0 + STUD_PITCH * j as f64);
            let centre = place.at(a, x, top + STUD_HIGH / 2.0);
            let way = (place.at(a + 0.1, x, top) - place.at(a - 0.1, x, top)).normalize_or_zero();
            let out = (place.at(a, x + 0.1, top) - place.at(a, x - 0.1, top)).normalize_or_zero();
            let up = out.cross(way).normalize_or_zero();
            let up = if up.y < 0.0 { -up } else { up };
            let mut stud = crate::road_props::cuboid(
                centre,
                [way, up, out],
                [STUD / 2.0, STUD_HIGH / 2.0, STUD / 2.0],
            );
            stud.pieces.clear();
            add(body, stud);
        }
    }
}

/// `lines` of raised letters `height` tall, their middle `middle` units
/// out and `y` up at `along`, reading from the street: the first line
/// farthest from it, as a page's top.
#[allow(clippy::too_many_arguments)]
fn words(
    body: &mut Body,
    place: &Place,
    along: f64,
    middle: f64,
    y: f64,
    lines: &[&str],
    height: f64,
    depth: f64,
) {
    let centre = place.at(along, middle, y);
    // Toward the curb's back from the street, and the reader's right as
    // they face it: along the road, tipped with its slope.
    let toward = place.at(along, middle + 1.0, y) - centre;
    let toward = DVec3::new(toward.x, 0.0, toward.z).normalize_or_zero();
    let flat_right = toward.cross(DVec3::Y);
    let ahead =
        (place.at(along + 0.5, middle, y) - place.at(along - 0.5, middle, y)).normalize_or_zero();
    let reading = if ahead.dot(flat_right) >= 0.0 {
        ahead
    } else {
        -ahead
    };
    let pitch = height * 1.5;
    let block = pitch * (lines.len() as f64 - 1.0) + height;
    for (k, text) in lines.iter().enumerate() {
        let long = stencil::text_length(text) * height;
        // The page's top is away from the street.
        let bottom = block / 2.0 - k as f64 * pitch - height;
        let origin = centre - reading * (long / 2.0) + toward * bottom;
        add(
            body,
            stencil::weighted_letters(text, height, LETTER_STROKE, origin, reading, toward, depth),
        );
    }
}

/// The grate between `start` and `end` along the line: its frame, its
/// rim standing over the plate on three sides, and its plate with its
/// slots, each slot's walls going down to the dark basin.
fn grate(bodies: &mut Bodies, place: &Place, s: &Section, (start, end): (f64, f64)) {
    let at = |a: f64, x: f64| place.at(a, x, s.plate(x));
    let rim = |a: f64, x: f64| place.at(a, x, s.rim(x));
    let low = |a: f64, x: f64| place.at(a, x, s.ground(x) - MM);
    let (a0, a1) = (start + FRAME, end - FRAME);
    let (x0, x1) = (s.outer + FRAME, s.face);
    // The frame: a band round three sides (the curb box stands on the
    // fourth), in pieces along so it follows a curve, its inner edge
    // stepping down to the plate and its outer edge down to the road.
    let steps = COLUMNS;
    let along = |k: usize, from: f64, to: f64| from + (to - from) * k as f64 / steps as f64;
    for k in 0..steps {
        let (p, q) = (along(k, start, end), along(k + 1, start, end));
        flat(
            &mut bodies.worn,
            [rim(p, s.outer), rim(q, s.outer), rim(q, x0), rim(p, x0)],
        );
        side(
            &mut bodies.grime,
            [rim(p, s.outer), rim(q, s.outer)],
            [low(p, s.outer), low(q, s.outer)],
            at(p, s.outer) - at(p, x0),
        );
        let (p, q) = (along(k, a0, a1), along(k + 1, a0, a1));
        side(
            &mut bodies.grime,
            [rim(p, x0), rim(q, x0)],
            [at(p, x0), at(q, x0)],
            at(p, x1) - at(p, x0),
        );
    }
    let mut across: Vec<f64> = (0..=ROWS)
        .map(|k| x0 + (x1 - x0) * k as f64 / ROWS as f64)
        .collect();
    across.insert(0, s.outer);
    for (from, to, edge, inside) in [(start, a0, start, a0), (a1, end, end, a1)] {
        let middle = (start + end) / 2.0;
        for pair in across.windows(2) {
            let (x, y) = (pair[0], pair[1]);
            flat(
                &mut bodies.worn,
                [rim(from, x), rim(to, x), rim(to, y), rim(from, y)],
            );
            // Its end, down to the pan beside.
            side(
                &mut bodies.grime,
                [rim(edge, x), rim(edge, y)],
                [low(edge, x), low(edge, y)],
                at(edge, x) - at(middle, x),
            );
            // Its inner edge, down to the plate.
            if x >= x0 - 1e-9 {
                side(
                    &mut bodies.grime,
                    [rim(inside, x), rim(inside, y)],
                    [at(inside, x), at(inside, y)],
                    at(middle, x) - at(inside, x),
                );
            }
        }
    }
    // The plate: a cell round each slot, its top ringing the slot and the
    // slot's walls down to the basin.
    let (du, dx) = ((a1 - a0) / COLUMNS as f64, (x1 - x0) / ROWS as f64);
    let ring = slot_ring(du, dx);
    for column in 0..COLUMNS {
        for row in 0..ROWS {
            let (cu, cx) = (
                a0 + du * (column as f64 + 0.5),
                x0 + dx * (row as f64 + 0.5),
            );
            for k in 0..ring.len() {
                let ((h0, r0), (h1, r1)) = (ring[k], ring[(k + 1) % ring.len()]);
                let point = |o: DVec2| (cu + o.x, cx + o.y);
                let [(ha, hx), (hb, hy), (ra, rx), (rb, ry)] =
                    [point(h0), point(h1), point(r0), point(r1)];
                flat(
                    &mut bodies.worn,
                    [at(ra, rx), at(rb, ry), at(hb, hy), at(ha, hx)],
                );
                // The bar's side catches the light near its top; below,
                // it's in the drop's dark.
                let lit = |a: f64, x: f64| {
                    place.at(a, x, (s.plate(x) - LIT_WALL).max(s.floor_at(x) + MM))
                };
                let out = at(cu, cx) - at(ha, hx);
                side(
                    &mut bodies.grime,
                    [at(hb, hy), at(ha, hx)],
                    [lit(hb, hy), lit(ha, hx)],
                    out,
                );
                side(
                    &mut bodies.dark,
                    [lit(hb, hy), lit(ha, hx)],
                    [
                        place.at(hb, hy, s.floor_at(hy)),
                        place.at(ha, hx, s.floor_at(hx)),
                    ],
                    out,
                );
            }
        }
    }
}

/// A slot's outline in its cell (`du` along by `dx` across, round its
/// middle), each corner with the point of the cell's edge straight out
/// from the middle past it: (slot, edge) offsets (along, across), going
/// round, the cell's four corners among the edge points.
fn slot_ring(du: f64, dx: f64) -> Vec<(DVec2, DVec2)> {
    let radius = SLOT_WIDE / 2.0;
    let reach = (SLOT_LONG / 2.0 - radius).max(0.0);
    let mut angles: Vec<f64> = (0..SLOT_SIDES)
        .map(|k| std::f64::consts::TAU * k as f64 / SLOT_SIDES as f64)
        .chain(
            [(1.0, 1.0), (-1.0, 1.0), (-1.0, -1.0), (1.0, -1.0)]
                .map(|(u, x): (f64, f64)| (x * dx).atan2(u * du).rem_euclid(std::f64::consts::TAU)),
        )
        .collect();
    angles.sort_by(f64::total_cmp);
    angles.dedup_by(|a, b| (*a - *b).abs() < 1e-9);
    angles
        .into_iter()
        .map(|angle| {
            let way = DVec2::new(angle.cos(), angle.sin());
            // Out to the slot's edge: as far as its middle line plus its
            // radius (a convex shape round the middle, so the distance
            // only grows out along the way).
            let distance = |t: f64| {
                let p = way * t;
                DVec2::new(p.x - p.x.clamp(-reach, reach), p.y).length()
            };
            let (mut low, mut high) = (0.0, reach + radius);
            for _ in 0..40 {
                let mid = (low + high) / 2.0;
                if distance(mid) < radius {
                    low = mid;
                } else {
                    high = mid;
                }
            }
            let edge = (du / 2.0 / way.x.abs().max(1e-12)).min(dx / 2.0 / way.y.abs().max(1e-12));
            (way * low, way * edge)
        })
        .collect()
}

/// A box outline from `left` to `right` across and `bottom` to `top`.
fn rectangle(left: f64, right: f64, bottom: f64, top: f64) -> Vec<DVec2> {
    vec![
        DVec2::new(left, bottom),
        DVec2::new(right, bottom),
        DVec2::new(right, top),
        DVec2::new(left, top),
    ]
}

/// Adds `part` to `into`.
fn add(into: &mut Body, part: Body) {
    let base = into.positions.len() as u32;
    into.positions.extend(part.positions);
    into.normals.extend(part.normals);
    into.uvs.extend(part.uvs);
    into.indices
        .extend(part.indices.into_iter().map(|i| i + base));
    into.pieces.extend(part.pieces);
}

/// Adds the face `p` (four corners, about flat) to `body`, facing up.
fn flat(body: &mut Body, p: [DVec3; 4]) {
    triangle(body, [p[0], p[1], p[2]], DVec3::Y);
    triangle(body, [p[0], p[2], p[3]], DVec3::Y);
}

/// Adds the upright face from `high` (two corners) down to `low`, facing
/// `out`.
fn side(body: &mut Body, high: [DVec3; 2], low: [DVec3; 2], out: DVec3) {
    triangle(body, [high[0], high[1], low[1]], out);
    triangle(body, [high[0], low[1], low[0]], out);
}

/// Adds triangle `p`, turned to face `out`; its pattern laid from above
/// (or from the side, for an upright face), [`TILE`] units a copy.
fn triangle(body: &mut Body, p: [DVec3; 3], out: DVec3) {
    let normal = (p[1] - p[0]).cross(p[2] - p[0]);
    if normal.length_squared() < 1e-18 {
        return;
    }
    let (p, normal) = if normal.dot(out) < 0.0 {
        ([p[0], p[2], p[1]], -normal)
    } else {
        (p, normal)
    };
    let normal = normal.normalize();
    let base = body.positions.len() as u32;
    for q in p {
        body.positions.push([q.x as f32, q.y as f32, q.z as f32]);
        body.normals
            .push([normal.x as f32, normal.y as f32, normal.z as f32]);
        let uv = if normal.y.abs() > 0.7 {
            [q.x / TILE, q.z / TILE]
        } else {
            [(q.x + q.z) / TILE, q.y / TILE]
        };
        body.uvs.push([uv[0] as f32, uv[1] as f32]);
    }
    body.indices.extend([base, base + 1, base + 2]);
}
