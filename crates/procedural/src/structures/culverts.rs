//! Box culverts: a precast concrete box through a road's fill where the
//! fill crosses a low point of the ground (a stream's bed), so water
//! passes under the road, as on Paul's road asset sheet (concrete box
//! culvert and drainage). Sized as standard precast boxes are (a span a
//! quarter wider than its rise, 1.2 m to 3 m high, 200 mm walls), with a
//! headwall, two wing walls flared 30° holding the fill's slope back and
//! a concrete apron with a cutoff wall at each end.
//!
//! Where they go is read from the ground beyond the fill's sloped sides,
//! which Apply never changes ([`toe`]), so a road finds the same culverts
//! before Apply and after, and Apply ([`lowered_at`], [`hole_mouths`])
//! opens the same mouths each time.

use axcenity_core::{Color3, Material, SampleRect, TerrainData};
use axcenity_mesh_edit::profile::Body;
use axcenity_terrain::Placement;
use glam::{DVec2, DVec3, Vec2};

use super::shapes::{self, Frame, loft, prism, rect, right_of};
use super::{Part, Piece, piece, put, stretches};
use crate::elevation::{Held, LONGEST_SKIRT, SKIRT_RUN};
use crate::paths::PathSettings;

/// Units in a metre.
const M: f64 = 1.0 / 0.35;
/// The box's walls, and its top and floor slabs.
const WALL: f64 = 0.2 * M;
const SLAB: f64 = 0.25 * M;
/// The least earth over the box's top under the road's own buried
/// surface, and how deep that surface goes under the line.
const COVER: f64 = 0.6 * M;
const ROAD_BURY: f64 = 0.8;
/// The box's inside height: from 1.2 m to 3 m, in steps of 0.3 m.
const LOWEST_RISE: f64 = 1.2 * M;
const HIGHEST_RISE: f64 = 3.0 * M;
const RISE_STEP: f64 = 0.3 * M;
/// The box's inside width for each unit of its rise.
const WIDTH_PER_RISE: f64 = 1.25;
/// A headwall: how thick, how far past the box's walls each side and how
/// high over its top slab.
const HEADWALL: f64 = 0.3 * M;
const HEADWALL_PAST: f64 = 0.3 * M;
const HEADWALL_ABOVE: f64 = 0.3 * M;
/// Wing walls: how thick, their flare off the box's line, and how high
/// over the apron their far ends stand.
const WING: f64 = 0.3 * M;
const FLARE_DEGREES: f64 = 30.0;
const WING_END: f64 = 0.45 * M;
/// Frames along each wing wall.
const WING_STEPS: usize = 8;
/// Soil laid just under the ground round each mouth, behind the headwall
/// and out past the wing walls and the apron's far edge: how far out from
/// the apron's outline (past a wall's line), how far under the ground,
/// how thick it collides and how far apart its points are. Apply opens
/// the ground's cells along the walls (else their triangles slope down
/// through the walls onto the apron) and this is what shows through a
/// cell's part past a wall, rather than the sky under the terrain. It
/// follows the ground, as a flat strip under a bank would leave a gap
/// under the bank's edge to see the sky through slantwise. A cell along
/// a wall reaches at most its diagonal past the wall, so it covers cells
/// up to 2 units.
const BACKFILL: f64 = 3.5;
const BACKFILL_UNDER: f64 = 0.1;
/// Units under the ground the soil lies over a holed cell, where none of
/// the ground is drawn: just under, so it meets the cells round it with
/// no step.
const BACKFILL_ON_HOLES: f64 = 0.02;
/// Pieces each side a holed cell's soil is cut into, so it can bend over
/// the box behind the headwall.
const HOLE_PIECES: usize = 4;
const BACKFILL_THICK: f64 = 0.3;
const BACKFILL_STEP: f64 = 0.5;
/// The most the backfill goes lower where the ground bends up: more
/// would leave a gap under a bank's edge, less let it show through.
const BACKFILL_BEND: f64 = 0.4;
/// How many of the backfill's squares a side one piece of it that
/// collides takes.
const BACKFILL_PIECE: usize = 4;
/// Cells along the walls Apply opens only on terrain this fine, as the
/// backfill covers no more.
const FINEST_OPENED: f64 = 2.05;
/// The apron: how thick, and its cutoff wall at the far edge, how deep
/// under the apron and how thick.
const APRON: f64 = 0.25 * M;
const CUTOFF: f64 = 0.6 * M;
const CUTOFF_THICK: f64 = 0.3 * M;
/// How far the apron's top stands over the bed found at the toe: Apply
/// lowers the ground between the wing walls to the bed, just under it.
const BED_ABOVE: f64 = 0.08 * M;
/// How much the graded outlet past an apron falls for each unit across
/// to the box's line.
const CROSS_FALL: f64 = 0.004;
/// A culvert's low point: the fill there at least this much deeper than
/// `NEAR` units either way along the road, unless it's the fill's deepest.
const DIP: f64 = 1.0;
const NEAR: f64 = 20.0;
/// Units along the road between culverts, at the least, and the most a
/// road has.
const APART: f64 = 60.0;
const MOST: usize = 8;
/// Units the ground may stand above the fill's slope and still be on it.
const ON_SLOPE: f64 = 0.2;

/// The box culverts' cast concrete: a little lighter than a bridge's, as
/// precast pieces are.
const CULVERT_CONCRETE: Color3 = Color3::new(0.64, 0.63, 0.6);
/// The backfill's soil, as the fill's slope reads.
const BACKFILL_SOIL: Color3 = Color3::new(0.56, 0.46, 0.33);

/// One box culvert through a road's fill, square across the road.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Culvert {
    /// Where its line crosses the road's line, and its way out to the
    /// road's right (flat, unit long).
    pub middle: DVec3,
    pub out: DVec3,
    /// The apron's top at its right end (out along `out`) and its left.
    pub bed: [f64; 2],
    /// Inside, units high and wide.
    pub rise: f64,
    pub width: f64,
    /// Units out from the road's line to each headwall's outside face,
    /// right then left.
    pub ends: [f64; 2],
    /// Each wing wall's top over the apron (right end then left, its
    /// wall toward the road's start then the other), at each of its
    /// frames: the fill's slope, or the ground it holds back if higher.
    pub wing_tops: [[[f64; WING_STEPS + 1]; 2]; 2],
}

/// The two wing walls' hands: which side of the box each is on.
const HANDS: [f64; 2] = [1.0, -1.0];

impl Culvert {
    /// Units from the apron's top to the top of the headwall.
    fn head(&self) -> f64 {
        self.rise + SLAB + HEADWALL_ABOVE
    }

    /// Units out along the box's line (from a headwall's face) an apron
    /// reaches: as far as the fill's slope would come down to the bed.
    fn apron_long(&self) -> f64 {
        self.head() * f64::from(SKIRT_RUN)
    }

    /// Units out from the road's line Apply reaches to lower its aprons
    /// and grade the ground past them.
    pub(crate) fn reach(&self) -> f64 {
        self.ends[0].max(self.ends[1]) + 2.0 * self.apron_long() + 4.0
    }

    /// The `side`'s wing wall on `hand`: where its middle starts at the
    /// headwall's face (on the apron), its way out, its way out from the
    /// apron (square to its way) and how long it is.
    fn wing(&self, side: usize, hand: f64) -> (DVec3, DVec3, DVec3, f64) {
        let (at, way, across) = self.mouth(side);
        let flare = FLARE_DEGREES.to_radians();
        let start = at + across * (hand * (self.width / 2.0 + WING / 2.0));
        let dir = (way * flare.cos() + across * (hand * flare.sin())).normalize();
        (
            start,
            dir,
            right_of(dir) * hand,
            self.apron_long() / flare.cos(),
        )
    }

    /// The fill's slope over the apron at `t` units along a wing wall.
    fn slope_at(&self, t: f64) -> f64 {
        self.head() - t * FLARE_DEGREES.to_radians().cos() / f64::from(SKIRT_RUN)
    }

    /// The `side`'s (0 right, 1 left) headwall face's middle on the
    /// apron, its way out, and the way across the box.
    fn mouth(&self, side: usize) -> (DVec3, DVec3, DVec3) {
        let sign = if side == 0 { 1.0 } else { -1.0 };
        let way = self.out * sign;
        let mut at = self.middle + way * self.ends[side];
        at.y = self.bed[side];
        (at, way, right_of(way))
    }

    /// The `side`'s apron's corners seen from above (world X, Z): from
    /// the headwall's face between the box's walls out between the wing
    /// walls' inner faces.
    fn apron_outline(&self, side: usize) -> [DVec2; 4] {
        let (at, way, across) = self.mouth(side);
        let long = self.apron_long();
        let spread = self.width / 2.0 + long * FLARE_DEGREES.to_radians().tan();
        let near = self.width / 2.0;
        let flat = |p: DVec3| DVec2::new(p.x, p.z);
        [
            flat(at - across * near),
            flat(at + across * near),
            flat(at + way * long + across * spread),
            flat(at + way * long - across * spread),
        ]
    }
}

/// The box culverts `path` lays through its fill along `line` (held up
/// by `held`), with `shelf` (units out, right then left) the level ground
/// Apply keeps beside the road before its slopes start, reading the
/// ground through `ground`. None unless the path lays culverts.
pub(crate) fn culverts(
    path: &PathSettings,
    shelf: [f64; 2],
    line: &[DVec3],
    held: &[Held],
    ground: &impl Fn(DVec2) -> Option<f64>,
    tops: &impl Fn(DVec2) -> Option<f64>,
) -> Vec<Culvert> {
    if !path.culverts || line.len() < 2 {
        return Vec::new();
    }
    let frames = shapes::frames(line);
    let edge = f64::from(path.ground_offset(path.span()));
    let shelf = shelf.map(|s| s.max(f64::from(path.span())));
    let need = ROAD_BURY + COVER + SLAB + LOWEST_RISE;
    let mut found = Vec::new();
    for stretch in stretches(line, held, ground) {
        if stretch.part != Part::Fill {
            continue;
        }
        let run = &frames[stretch.from..=stretch.to];
        // Each frame's bed each side, and how deep the fill is there.
        let beds: Vec<Option<[f64; 2]>> = run
            .iter()
            .map(|f| {
                let top = f.at.y + edge;
                Some([
                    toe(ground, tops, f, 1.0, shelf[0], top)?,
                    toe(ground, tops, f, -1.0, shelf[1], top)?,
                ])
            })
            .collect();
        let depth = |k: usize| beds[k].map_or(0.0, |b| run[k].at.y - b[0].max(b[1]));
        let deepest = (0..run.len()).map(depth).fold(0.0, f64::max);
        let near = |k: usize, by: f64| {
            let along = run[k].along + by;
            let j = run.partition_point(|f| f.along < along).min(run.len() - 1);
            depth(j)
        };
        let mut candidates: Vec<usize> = (0..run.len())
            .filter(|&k| {
                let d = depth(k);
                d >= need
                    && (d >= deepest - 1e-6
                        || (d - near(k, -NEAR) >= DIP && d - near(k, NEAR) >= DIP))
            })
            .collect();
        // Deepest first, then along the road.
        candidates.sort_by(|&a, &b| depth(b).total_cmp(&depth(a)).then(a.cmp(&b)));
        let beds_of = |f: &Frame| {
            let top = f.at.y + edge;
            Some([
                toe(ground, tops, f, 1.0, shelf[0], top)?,
                toe(ground, tops, f, -1.0, shelf[1], top)?,
            ])
        };
        let mut taken: Vec<f64> = Vec::new();
        for k in candidates {
            if found.len() + taken.len() >= MOST {
                break;
            }
            if taken.iter().any(|&t| (t - run[k].along).abs() < APART) {
                continue;
            }
            // Where the road's toes stay in the same cells as this
            // frame's is one place: the culvert goes in its middle, found
            // to within a hundredth, so it's the same place however far
            // apart the line's points are (Apply's and the road's differ)
            // and whichever of its frames the ground made first.
            let Some(found_beds) = beds[k] else {
                continue;
            };
            let same = |b: Option<[f64; 2]>| {
                b.is_some_and(|b| (0..2).all(|s| (b[s] - found_beds[s]).abs() < 1e-9))
            };
            let (mut lo, mut hi) = (k, k);
            while lo > 0 && same(beds[lo - 1]) {
                lo -= 1;
            }
            while hi + 1 < run.len() && same(beds[hi + 1]) {
                hi += 1;
            }
            let edge_between = |inside: f64, outside: f64| {
                let (mut inside, mut outside) = (inside, outside);
                while (outside - inside).abs() > 0.01 {
                    let m = (inside + outside) / 2.0;
                    if same(beds_of(&frame_at(run, m))) {
                        inside = m;
                    } else {
                        outside = m;
                    }
                }
                inside
            };
            let from = if lo > 0 {
                edge_between(run[lo].along, run[lo - 1].along)
            } else {
                run[lo].along
            };
            let to = if hi + 1 < run.len() {
                edge_between(run[hi].along, run[hi + 1].along)
            } else {
                run[hi].along
            };
            let f = frame_at(run, (from + to) / 2.0);
            taken.push(f.along);
            let bed = found_beds.map(|b| b + BED_ABOVE);
            let room = f.at.y - ROAD_BURY - COVER - SLAB - bed[0].max(bed[1]);
            let rise = ((room / RISE_STEP).floor() * RISE_STEP).clamp(LOWEST_RISE, HIGHEST_RISE);
            let width = (rise * WIDTH_PER_RISE / RISE_STEP).round() * RISE_STEP;
            let head = rise + SLAB + HEADWALL_ABOVE;
            // Each headwall where the fill's slope comes down to its top.
            let ends = [0, 1].map(|side| {
                let slope_drop = f.at.y + edge - (bed[side] + head);
                (shelf[side] + slope_drop * f64::from(SKIRT_RUN)).max(shelf[side] + HEADWALL)
            });
            let mut culvert = Culvert {
                middle: f.at,
                out: f.right,
                bed,
                rise,
                width,
                ends,
                wing_tops: [[[0.0; WING_STEPS + 1]; 2]; 2],
            };
            // Each wing wall's top slopes down in one straight line from
            // the headwall (as high as the fill's slope there) to its low
            // square end; Apply grades the ground beside it down to it.
            // (Not read from the ground, which Apply changes.)
            let head = culvert.slope_at(0.0).max(WING_END);
            let tops = std::array::from_fn(|k| {
                let t = k as f64 / WING_STEPS as f64;
                head + (WING_END - head) * t
            });
            culvert.wing_tops = [[tops; 2]; 2];
            found.push(culvert);
        }
    }
    found
}

/// The frame `along` units along `run` (frames in order), between its two
/// nearest.
fn frame_at(run: &[Frame], along: f64) -> Frame {
    let j = run
        .partition_point(|f| f.along < along)
        .clamp(1, run.len().max(2) - 1);
    if run.len() < 2 {
        return run[0];
    }
    let (a, b) = (run[j - 1], run[j]);
    let t = if b.along > a.along {
        ((along - a.along) / (b.along - a.along)).clamp(0.0, 1.0)
    } else {
        0.0
    };
    let way = a.way.lerp(b.way, t).try_normalize().unwrap_or(a.way);
    Frame {
        at: a.at.lerp(b.at, t),
        way,
        right: right_of(way),
        along,
    }
}

/// The ground at the foot of the fill's slope `sign` (1 right, -1 left)
/// of `frame`: walking out from `shelf`, the first ground not under the
/// slope down from `top`. Before Apply that's where the slope would meet
/// the ground; after it, the same ground just past the filled slope.
/// Read as `tops` reads it there: the highest corner of the terrain's
/// cell, which Apply never lowers the ground under.
fn toe(
    ground: &impl Fn(DVec2) -> Option<f64>,
    tops: &impl Fn(DVec2) -> Option<f64>,
    frame: &Frame,
    sign: f64,
    shelf: f64,
    top: f64,
) -> Option<f64> {
    let run_per_up = f64::from(SKIRT_RUN);
    let mut out_by = 0.0;
    let mut last = None;
    while out_by <= f64::from(LONGEST_SKIRT) {
        let p = frame.at + frame.right * (sign * (shelf + out_by));
        let slope = top - out_by / run_per_up;
        let at = DVec2::new(p.x, p.z);
        if ground(at)? > slope + ON_SLOPE {
            return tops(at);
        }
        last = Some(at);
        out_by += 1.0;
    }
    last.and_then(tops)
}

/// Lays each of `culverts` into `out`.
pub(crate) fn lay(
    culverts: &[Culvert],
    ground: &impl Fn(DVec2) -> Option<f64>,
    hole_cell: &impl Fn(DVec2) -> Option<[DVec2; 4]>,
    out: &mut Vec<Piece>,
) {
    let concrete = |name, body| piece(name, body, Material::Concrete, CULVERT_CONCRETE);
    for c in culverts {
        put(out, concrete("CulvertBarrels", barrel(c)));
        for side in [0, 1] {
            put(out, concrete("CulvertHeadwalls", headwall(c, side)));
            put(out, concrete("CulvertWingWalls", wing_walls(c, side)));
            put(out, concrete("CulvertAprons", apron(c, side)));
            put(
                out,
                piece(
                    "CulvertBackfill",
                    backfill(c, side, ground, hole_cell),
                    Material::Sand,
                    BACKFILL_SOIL,
                ),
            );
        }
    }
}

/// Two frames along the box's line, from `a` to `b` units out (right of
/// the road), at heights `ya` and `yb`.
fn along_box(c: &Culvert, a: f64, b: f64, ya: f64, yb: f64) -> [Frame; 2] {
    let at = |s: f64, y: f64| {
        let mut p = c.middle + c.out * s;
        p.y = y;
        p
    };
    let way = c.out;
    [
        Frame {
            at: at(a, ya),
            way,
            right: right_of(way),
            along: a,
        },
        Frame {
            at: at(b, yb),
            way,
            right: right_of(way),
            along: b,
        },
    ]
}

/// The box from one headwall's back to the other's: its floor, walls and
/// top, its floor falling with the bed from end to end.
fn barrel(c: &Culvert) -> Body {
    let (a, b) = (-(c.ends[1] - HEADWALL), c.ends[0] - HEADWALL);
    let frames = along_box(c, a, b, c.bed[1], c.bed[0]);
    let (inner, outer) = (c.width / 2.0, c.width / 2.0 + WALL);
    let mut body = Body::default();
    for section in [
        rect(-outer, outer, -SLAB, 0.0),
        rect(-outer, outer, c.rise, c.rise + SLAB),
        rect(-outer, -inner, 0.0, c.rise),
        rect(inner, outer, 0.0, c.rise),
    ] {
        shapes::add(&mut body, loft(&frames, &[section.clone(), section], 0.0));
    }
    body
}

/// The `side`'s headwall: round the box's mouth, a jamb each side, a
/// band over it and a sill under it, down to the apron's foot.
fn headwall(c: &Culvert, side: usize) -> Body {
    let (from, to) = if side == 0 {
        (c.ends[0] - HEADWALL, c.ends[0])
    } else {
        (-c.ends[1], -c.ends[1] + HEADWALL)
    };
    let y = c.bed[side];
    let frames = along_box(c, from, to, y, y);
    let (inner, outer) = (c.width / 2.0, c.width / 2.0 + WALL + HEADWALL_PAST);
    let top = c.head();
    let mut body = Body::default();
    for section in [
        rect(-outer, -inner, -APRON, top),
        rect(inner, outer, -APRON, top),
        rect(-inner, inner, c.rise, top),
        rect(-inner, inner, -APRON, 0.0),
    ] {
        shapes::add(&mut body, loft(&frames, &[section.clone(), section], 0.0));
    }
    body
}

/// The frames along the `side`'s wing wall on `hand`.
fn wing_frames(c: &Culvert, side: usize, hand: f64) -> Vec<Frame> {
    let (start, dir, _, long) = c.wing(side, hand);
    (0..=WING_STEPS)
        .map(|k| {
            let t = long * k as f64 / WING_STEPS as f64;
            Frame {
                at: start + dir * t,
                way: dir,
                right: right_of(dir),
                along: t,
            }
        })
        .collect()
}

/// The `side`'s two wing walls: from the headwall's ends at the box's
/// sides, flaring out as far as the apron, their tops coming down with
/// the fill's slope (or the ground they hold back, where higher).
fn wing_walls(c: &Culvert, side: usize) -> Body {
    let mut body = Body::default();
    for (h, hand) in HANDS.into_iter().enumerate() {
        let frames = wing_frames(c, side, hand);
        let sections: Vec<Vec<DVec2>> = c.wing_tops[side][h]
            .iter()
            .map(|&top| rect(-WING / 2.0, WING / 2.0, -APRON, top))
            .collect();
        shapes::add(&mut body, loft(&frames, &sections, 0.0));
        // The flared wall's root stands square to it, so its inner half
        // stands out from the headwall's face: a wedge of the same wall
        // fills the corner back to the face.
        let (start, dir, outward, _) = c.wing(side, hand);
        let (_, way, _) = c.mouth(side);
        let inner = start - outward * (WING / 2.0);
        let ahead = (inner - start).dot(way);
        if ahead > 1e-9 {
            let back = inner - dir * (ahead / dir.dot(way));
            let flat = |p: DVec3| DVec2::new(p.x, p.z);
            let y = c.bed[side];
            shapes::add(
                &mut body,
                prism(
                    &[flat(start), flat(inner), flat(back)],
                    y - APRON,
                    y + c.wing_tops[side][h][0],
                ),
            );
        }
    }
    body
}

/// The `side`'s backfill: a skin of soil just under the `ground` behind
/// its headwall and round its apron outside it, never low enough behind
/// the headwall's face to show across the box's mouth.
fn backfill(
    c: &Culvert,
    side: usize,
    ground: &impl Fn(DVec2) -> Option<f64>,
    hole_cell: &impl Fn(DVec2) -> Option<[DVec2; 4]>,
) -> Body {
    let mut body = Body::default();
    let (at, way, across) = c.mouth(side);
    let long = c.apron_long();
    let spread = c.width / 2.0 + long * FLARE_DEGREES.to_radians().tan();
    let outline = c.apron_outline(side);
    let reach = WING + BACKFILL;
    let beside = c.width / 2.0 + WALL + HEADWALL_PAST;
    let box_top = c.bed[side] + c.rise + SLAB;
    // A grid out along the box's line from behind the headwall and
    // across it, `BACKFILL_STEP` apart.
    let (first, widest) = (-HEADWALL - BACKFILL, spread + reach);
    let rows = ((long + reach - first) / BACKFILL_STEP).ceil() as usize;
    let cols = (2.0 * widest / BACKFILL_STEP).ceil() as usize;
    let place = |i: f64, j: f64| (first + i * BACKFILL_STEP, j * BACKFILL_STEP - widest);
    let flat = |out_by: f64, aside: f64| {
        let p = at + way * out_by + across * aside;
        DVec2::new(p.x, p.z)
    };
    let heights: Vec<Vec<Option<f64>>> = (0..=rows)
        .map(|i| {
            (0..=cols)
                .map(|j| {
                    let (out_by, aside) = place(i as f64, j as f64);
                    ground(flat(out_by, aside))
                })
                .collect()
        })
        .collect();
    // Each point lowered by as much as the ground bends up round it (the
    // most its neighbours either way are higher on average), so the
    // skin's flat triangles stay under the ground's where it bends between
    // them, but not on a steady slope.
    let point = |i: usize, j: usize| {
        let (out_by, aside) = place(i as f64, j as f64);
        let p = flat(out_by, aside);
        let here = heights[i][j]?;
        let at = |a: isize, b: isize| {
            let (a, b) = (i.checked_add_signed(a)?, j.checked_add_signed(b)?);
            *heights.get(a)?.get(b)?
        };
        let mut bend: f64 = 0.0;
        for (a, b) in [(1, 0), (0, 1), (1, 1), (1, -1)] {
            if let (Some(u), Some(v)) = (at(a, b), at(-a, -b)) {
                bend = bend.max((u + v) / 2.0 - here);
            }
        }
        let mut y = here - bend.min(BACKFILL_BEND) - BACKFILL_UNDER;
        // Under the ground Apply grades round the wing walls, too.
        if let Some(cap) = capped_at(std::slice::from_ref(c), p.x as f32, p.y as f32) {
            y = y.min(f64::from(cap) - BACKFILL_UNDER);
        }
        if out_by < 0.0 && aside.abs() < beside {
            y = y.max(box_top);
        }
        Some(DVec3::new(p.x, y, p.y))
    };
    let grid: Vec<Vec<Option<DVec3>>> = (0..=rows)
        .map(|i| (0..=cols).map(|j| point(i, j)).collect())
        .collect();
    let wanted = |i: usize, j: usize| {
        let (out_by, aside) = place(i as f64 + 0.5, j as f64 + 0.5);
        let p = flat(out_by, aside);
        let behind = out_by <= 0.0 && aside.abs() <= beside + BACKFILL;
        !inside(&outline, p) && (behind || outline_distance(&outline, p) <= reach)
    };
    let square = |i: usize, j: usize| -> Option<[DVec3; 4]> {
        if !wanted(i, j) {
            return None;
        }
        let corners = [
            grid[i][j]?,
            grid[i + 1][j]?,
            grid[i + 1][j + 1]?,
            grid[i][j + 1]?,
        ];
        // A square behind the face over the box stays over it, though its
        // front corners are past the face: else it slopes down to the
        // ground there, through the headwall's opening.
        let (out_by, aside) = place(i as f64 + 0.5, j as f64 + 0.5);
        let over_box = out_by < 0.0 && aside.abs() < beside;
        // And a corner over the apron is pulled back to its edge (a wing
        // wall's or the headwall's face), so no corner of the soil pokes
        // out of a wall's inner face.
        Some(corners.map(|p| {
            let y = if over_box { p.y.max(box_top) } else { p.y };
            let flat = DVec2::new(p.x, p.z);
            let flat = if inside(&outline, flat) {
                nearest_on_outline(&outline, flat)
            } else {
                flat
            };
            DVec3::new(flat.x, y, flat.y)
        }))
    };
    for bi in (0..rows).step_by(BACKFILL_PIECE) {
        for bj in (0..cols).step_by(BACKFILL_PIECE) {
            let mut corners = Vec::new();
            for i in bi..(bi + BACKFILL_PIECE).min(rows) {
                for j in bj..(bj + BACKFILL_PIECE).min(cols) {
                    let Some(q) = square(i, j) else { continue };
                    // (but a triangle pulled back over the apron's
                    // corner, between its two edges)
                    for tri in [[q[0], q[1], q[2]], [q[0], q[2], q[3]]] {
                        let middle = (tri[0] + tri[1] + tri[2]) / 3.0;
                        if !inside(&outline, DVec2::new(middle.x, middle.z)) {
                            shapes::upward(&mut body, &tri);
                        }
                    }
                    corners.extend(q);
                }
            }
            if corners.is_empty() {
                continue;
            }
            let under = corners.iter().map(|&p| p - DVec3::Y * BACKFILL_THICK);
            let hull: Vec<DVec3> = corners.iter().copied().chain(under).collect();
            body.pieces.push(
                hull.iter()
                    .map(|p| [p.x as f32, p.y as f32, p.z as f32])
                    .collect(),
            );
        }
    }
    // Over each holed cell round it, the cell's own ground (its corners'
    // heights, so along its edges it's where the cells round it are
    // drawn), outside the apron.
    let mut cells: Vec<[DVec2; 4]> = Vec::new();
    for i in 0..=rows * 2 {
        for j in 0..=cols * 2 {
            let (out_by, aside) = place(i as f64 / 2.0, j as f64 / 2.0);
            if let Some(cell) = hole_cell(flat(out_by, aside))
                && !cells.iter().any(|c| c[0].distance(cell[0]) < 1e-6)
            {
                cells.push(cell);
            }
        }
    }
    let lift = |p: DVec3| {
        let rel = DVec2::new(p.x, p.z) - DVec2::new(at.x, at.z);
        let (out_by, aside) = (
            rel.dot(DVec2::new(way.x, way.z)),
            rel.dot(DVec2::new(across.x, across.z)),
        );
        // Behind the headwall's face over the box, and on the face across
        // the mouth, kept over the box's top so it can't hang across the
        // opening (but not on the face past it, where a wing wall's root
        // stands lower).
        let behind = out_by < -1e-6 && aside.abs() < beside;
        let on_face = out_by < 1e-6 && aside.abs() < c.width / 2.0 + 1e-6;
        if behind || on_face {
            DVec3::new(p.x, p.y.max(box_top), p.z)
        } else {
            p
        }
    };
    for cell in cells {
        let Some(mut heights) = cell
            .iter()
            .map(|&p| ground(p).map(|y| y - BACKFILL_ON_HOLES))
            .collect::<Option<Vec<f64>>>()
        else {
            continue;
        };
        // A corner on the apron was lowered to the bed: the soil outside
        // the wall carries on from the cell's corners outside instead,
        // rather than sloping down to the bed under the wall and leaving
        // a trench beside it.
        let on_apron: Vec<bool> = cell.iter().map(|&p| inside(&outline, p)).collect();
        if on_apron.iter().all(|&a| a) {
            continue;
        }
        let before = heights.clone();
        for k in 0..4 {
            if !on_apron[k] {
                continue;
            }
            let (next, back, across) = ((k + 1) % 4, (k + 3) % 4, (k + 2) % 4);
            heights[k] = match (on_apron[next], on_apron[back], on_apron[across]) {
                // Carrying the cell's slope on over the corner (but not
                // under the corners either side).
                (false, false, false) => (before[next] + before[back] - before[across])
                    .max(before[next].min(before[back])),
                (false, _, _) => before[next],
                (_, false, _) => before[back],
                _ => before[across],
            };
        }
        // Bilinear between the corners (in order round the cell).
        let point = |u: f64, v: f64| {
            let flat = cell[0] * ((1.0 - u) * (1.0 - v))
                + cell[1] * (u * (1.0 - v))
                + cell[2] * (u * v)
                + cell[3] * ((1.0 - u) * v);
            let y = heights[0] * (1.0 - u) * (1.0 - v)
                + heights[1] * u * (1.0 - v)
                + heights[2] * u * v
                + heights[3] * (1.0 - u) * v;
            DVec3::new(flat.x, y, flat.y)
        };
        let n = HOLE_PIECES as f64;
        let mut hull = Vec::new();
        for a in 0..HOLE_PIECES {
            for b in 0..HOLE_PIECES {
                let (u0, u1, v0, v1) = (
                    a as f64 / n,
                    (a + 1) as f64 / n,
                    b as f64 / n,
                    (b + 1) as f64 / n,
                );
                let q = [point(u0, v0), point(u1, v0), point(u1, v1), point(u0, v1)];
                for tri in [[q[0], q[1], q[2]], [q[0], q[2], q[3]]] {
                    for part in outside_of(&outline, &tri) {
                        // No higher than Apply grades the ground round the
                        // wing walls, so none pokes up through a wall's top.
                        let part: Vec<DVec3> = part
                            .into_iter()
                            .map(|p| {
                                let p = lift(p);
                                let cap =
                                    capped_at(std::slice::from_ref(c), p.x as f32, p.z as f32);
                                let y = cap
                                    .map_or(p.y, |cap| p.y.min(f64::from(cap) - BACKFILL_ON_HOLES));
                                DVec3::new(p.x, y, p.z)
                            })
                            .collect();
                        hull.extend(part.iter().copied());
                        shapes::upward(&mut body, &part);
                    }
                }
            }
        }
        if !hull.is_empty() {
            let under = hull.iter().map(|&p| p - DVec3::Y * BACKFILL_THICK);
            let hull: Vec<DVec3> = hull.iter().copied().chain(under).collect();
            body.pieces.push(
                hull.iter()
                    .map(|p| [p.x as f32, p.y as f32, p.z as f32])
                    .collect(),
            );
        }
    }
    body
}

/// The parts of the triangle (or convex polygon) `points` outside the
/// convex `outline` (either winding), each convex, read from above.
fn outside_of(outline: &[DVec2], points: &[DVec3]) -> Vec<Vec<DVec3>> {
    let n = outline.len();
    let turn: f64 = (0..n)
        .map(|j| outline[j].perp_dot(outline[(j + 1) % n]))
        .sum::<f64>()
        .signum();
    // Each piece past one edge and inside those before it.
    let mut rest = points.to_vec();
    let mut parts = Vec::new();
    for j in 0..n {
        if rest.len() < 3 {
            break;
        }
        let (a, b) = (outline[j], outline[(j + 1) % n]);
        // Positive inside the outline.
        let side = |p: DVec3| turn * (b - a).perp_dot(DVec2::new(p.x, p.z) - a);
        let out = clip(&rest, |p| -side(p));
        if out.len() >= 3 {
            parts.push(out);
        }
        rest = clip(&rest, side);
    }
    parts
}

/// The part of convex polygon `points` where `side` is at least 0.
fn clip(points: &[DVec3], side: impl Fn(DVec3) -> f64) -> Vec<DVec3> {
    let mut out = Vec::new();
    for k in 0..points.len() {
        let (p, q) = (points[k], points[(k + 1) % points.len()]);
        let (sp, sq) = (side(p), side(q));
        if sp >= 0.0 {
            out.push(p);
        }
        if (sp >= 0.0) != (sq >= 0.0) {
            out.push(p + (q - p) * (sp / (sp - sq)));
        }
    }
    out
}

/// The `side`'s apron between the wing walls, with its cutoff wall down
/// along the far edge.
fn apron(c: &Culvert, side: usize) -> Body {
    let y = c.bed[side];
    let outline = c.apron_outline(side);
    let mut body = prism(&outline, y - APRON, y);
    let (at, way, across) = c.mouth(side);
    let long = c.apron_long();
    let spread = c.width / 2.0 + long * FLARE_DEGREES.to_radians().tan();
    let flat = |p: DVec3| DVec2::new(p.x, p.z);
    let cutoff = [
        flat(at + way * (long - CUTOFF_THICK) - across * spread),
        flat(at + way * (long - CUTOFF_THICK) + across * spread),
        flat(at + way * long + across * spread),
        flat(at + way * long - across * spread),
    ];
    shapes::add(&mut body, prism(&cutoff, y - APRON - CUTOFF, y - APRON));
    body
}

/// The height Apply lowers the ground at world (`x`, `z`) to near one of
/// `culverts`, on terrain whose cells are `step` across, if it does: on
/// an apron, to the bed just under its top, so the apron shows; past an
/// apron's far edge, level with the bed for a cell and a half (so no cell
/// slopes up over the apron's edge), then rising 1 in 2, an outlet graded
/// out of the ground. Both fall a little to the box's line, and nowhere
/// goes under the bed (the highest corner of the toe's cell): so no
/// corner of a cell the bed was read from moves, the road's other frames
/// find their toes higher than the culvert's, and the culvert is found in
/// the same place after.
pub(crate) fn lowered_at(culverts: &[Culvert], x: f32, z: f32, step: f64) -> Option<f32> {
    let p = DVec2::new(f64::from(x), f64::from(z));
    let flat = |v: DVec3| DVec2::new(v.x, v.z);
    let tan = FLARE_DEGREES.to_radians().tan();
    let lowered = culverts.iter().flat_map(|c| {
        [0, 1].into_iter().filter_map(move |side| {
            let (at, way, across) = c.mouth(side);
            let rel = p - flat(at);
            let (out_by, aside) = (rel.dot(flat(way)), rel.dot(flat(across)).abs());
            let bed = c.bed[side] - BED_ABOVE + aside * CROSS_FALL;
            if inside(&c.apron_outline(side), p) {
                return Some(bed);
            }
            let long = c.apron_long();
            let past = out_by - long;
            (past > 0.0 && past <= long && aside <= c.width / 2.0 + out_by * tan)
                .then(|| bed + (past - 1.5 * step).max(0.0) / f64::from(SKIRT_RUN))
        })
    });
    lowered.reduce(f64::min).map(|y| y as f32)
}

/// The most the ground at world (`x`, `z`) may stand round one of
/// `culverts`' wing walls: the wall's top nearest it, then rising 1 in
/// [`SKIRT_RUN`] away from the wall, so the ground is graded down to the
/// wall's straight top and round its low end. None away from them.
pub(crate) fn capped_at(culverts: &[Culvert], x: f32, z: f32) -> Option<f32> {
    let p = DVec2::new(f64::from(x), f64::from(z));
    let flat = |v: DVec3| DVec2::new(v.x, v.z);
    let reach = f64::from(LONGEST_SKIRT);
    let caps = culverts.iter().flat_map(|c| {
        [0, 1].into_iter().flat_map(move |side| {
            HANDS.into_iter().enumerate().filter_map(move |(h, hand)| {
                let (start, dir, outward, long) = c.wing(side, hand);
                let (_, way, _) = c.mouth(side);
                let (start, dir) = (flat(start), flat(dir).normalize());
                let along = (p - start).dot(dir);
                let out = (p - start).dot(flat(outward).normalize());
                // Only in front of the headwall's face, and outside the
                // wall but past its end (the apron inside is lowered).
                if (p - start).dot(flat(way)) < -1e-4 || (out < -WING / 2.0 && along <= long) {
                    return None;
                }
                let t = along.clamp(0.0, long);
                let away = (p.distance(start + dir * t) - WING / 2.0).max(0.0);
                if away > reach {
                    return None;
                }
                let tops = &c.wing_tops[side][h];
                let at = t / long * WING_STEPS as f64;
                let k = (at.floor() as usize).min(WING_STEPS - 1);
                let top = tops[k] + (tops[k + 1] - tops[k]) * (at - k as f64);
                Some(c.bed[side] + top - 0.05 + away / f64::from(SKIRT_RUN))
            })
        })
    });
    caps.reduce(f64::min).map(|y| y as f32)
}

/// Whether `p` is inside the convex `outline` (either winding).
fn inside(outline: &[DVec2], p: DVec2) -> bool {
    let n = outline.len();
    let sides: Vec<f64> = (0..n)
        .map(|j| {
            let (a, b) = (outline[j], outline[(j + 1) % n]);
            (b - a).perp_dot(p - a)
        })
        .collect();
    sides.iter().all(|&s| s >= 0.0) || sides.iter().all(|&s| s <= 0.0)
}

/// Holes `data`'s cells (placed by `placement`) round each of
/// `culverts`' mouths: across each mouth, where the ground steps from the
/// fill over the box down to the apron and would close it, and along the
/// wing walls and headwall, where a cell's triangles slope from the fill
/// down onto the apron. The headwall, walls, apron and backfill cover
/// what's holed. Returns how many cells it holed.
pub(crate) fn hole_mouths(
    data: &mut TerrainData,
    placement: &Placement,
    culverts: &[Culvert],
) -> usize {
    let (size_x, size_z) = data.size();
    if culverts.is_empty() || size_x < 2 || size_z < 2 {
        return 0;
    }
    let step = f64::from(placement.cell_size(data).max_element());
    let flat = |v: DVec3| DVec2::new(v.x, v.z);
    let mut cells = Vec::new();
    let mut rect: Option<SampleRect> = None;
    for c in culverts {
        for side in [0, 1] {
            let (at, way, across) = c.mouth(side);
            let outline = c.apron_outline(side);
            // Every cell near the mouth and the apron, a cell over.
            let spread = c.width / 2.0 + c.apron_long() * FLARE_DEGREES.to_radians().tan();
            let corners = [
                at - way * (HEADWALL + 2.0 * step) - across * (spread + 2.0 * step),
                at - way * (HEADWALL + 2.0 * step) + across * (spread + 2.0 * step),
                at + way * (c.apron_long() + 2.0 * step) - across * (spread + 2.0 * step),
                at + way * (c.apron_long() + 2.0 * step) + across * (spread + 2.0 * step),
            ];
            let (mut low, mut high) = (Vec2::splat(f32::MAX), Vec2::splat(f32::MIN));
            for p in corners {
                let g = placement.to_grid(data, p.x as f32, p.z as f32);
                (low, high) = (low.min(g), high.max(g));
            }
            if low.x > (size_x - 1) as f32
                || low.y > (size_z - 1) as f32
                || high.x < 0.0
                || high.y < 0.0
            {
                continue;
            }
            let clamp = |v: f32, size: usize| (v.max(0.0) as usize).min(size - 2);
            let (x0, x1) = (clamp(low.x.floor(), size_x), clamp(high.x.ceil(), size_x));
            let (z0, z1) = (clamp(low.y.floor(), size_z), clamp(high.y.ceil(), size_z));
            let (x2, z2) = ((x1 + 2).min(size_x), (z1 + 2).min(size_z));
            rect = Some(rect.map_or(SampleRect::new(x0, z0, x2, z2), |r| {
                SampleRect::new(r.x0.min(x0), r.z0.min(z0), r.x1.max(x2), r.z1.max(z2))
            }));
            let open_top = at.y + c.rise * 0.2;
            let apron_top = at.y + 0.02;
            let along_walls = step <= FINEST_OPENED;
            for cz in z0..=z1 {
                for cx in x0..=x1 {
                    if data.is_hole(cx, cz) {
                        continue;
                    }
                    let centre =
                        placement.to_world_xz(data, Vec2::new(cx as f32 + 0.5, cz as f32 + 0.5));
                    let centre = DVec2::new(f64::from(centre.x), f64::from(centre.y));
                    let off = centre - flat(at);
                    let out_by = off.dot(flat(way));
                    let aside = off.dot(flat(across)).abs();
                    let highest = f64::from(
                        placement.world_y(
                            [(0, 0), (1, 0), (0, 1), (1, 1)]
                                .iter()
                                .map(|&(dx, dz)| data.heights()[(cz + dz) * size_x + cx + dx])
                                .fold(f32::NEG_INFINITY, f32::max),
                        ),
                    );
                    // Across the mouth itself.
                    let mouth = out_by >= -HEADWALL - step
                        && out_by <= step / 2.0
                        && aside <= c.width / 2.0 + step / 2.0
                        && highest > open_top;
                    // Over the apron along its walls and headwall, and
                    // at its far corners (the ground past its far edge is
                    // graded level, so no cell between there rises).
                    let near_apron = inside(&outline, centre)
                        || outline_distance(&outline, centre) <= 0.75 * step;
                    let walls = along_walls
                        && near_apron
                        && out_by >= -HEADWALL - step
                        && out_by <= c.apron_long() + 0.5 * step
                        && highest > apron_top;
                    if mouth || walls {
                        cells.push(cz * size_x + cx);
                    }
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

/// How far `p` is from the convex `outline`'s nearest edge.
/// The point on `outline`'s edges nearest `p`.
fn nearest_on_outline(outline: &[DVec2], p: DVec2) -> DVec2 {
    let n = outline.len();
    (0..n)
        .map(|j| {
            let (a, b) = (outline[j], outline[(j + 1) % n]);
            let t = ((p - a).dot(b - a) / (b - a).length_squared()).clamp(0.0, 1.0);
            a + (b - a) * t
        })
        .min_by(|a, b| a.distance(p).total_cmp(&b.distance(p)))
        .unwrap_or(p)
}

fn outline_distance(outline: &[DVec2], p: DVec2) -> f64 {
    let n = outline.len();
    (0..n)
        .map(|j| {
            let (a, b) = (outline[j], outline[(j + 1) % n]);
            let t = ((p - a).dot(b - a) / (b - a).length_squared()).clamp(0.0, 1.0);
            p.distance(a + (b - a) * t)
        })
        .fold(f64::MAX, f64::min)
}
