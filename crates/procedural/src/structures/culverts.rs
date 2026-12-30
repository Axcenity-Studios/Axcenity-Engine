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
/// Soil round each mouth, over the ground's cells Apply opens along the
/// walls (else their triangles slope down through the walls onto the
/// apron), so it's what shows through a cell's part past a wall rather
/// than the sky under the terrain: how far out from the apron's outline
/// (past a wall's line) it's looked for, and the ground's paint is its
/// layer. A cell along a wall reaches at most its diagonal past the wall,
/// and the ring round those (see [`BENT_DEGREES`]) a cell further, so it
/// covers cells up to 2 units.
const BACKFILL: f64 = 5.0;
/// Units over the ground the soil lies over a holed cell, where none of
/// the ground is drawn: just over, so it meets the cells round it with no
/// step, and no sky shows through under the ground's edge (the soil's
/// sides hang down past it).
const BACKFILL_OVER_HOLES: f64 = 0.01;
/// Units the soil stays under where Apply grades the ground round the
/// walls, so it never shows through a wall's top.
const UNDER_CAP: f64 = 0.02;
/// Degrees the ground's drawn light may bend at a cell's corner from the
/// cell's own surface before Apply holes the cell too (for the soil to
/// cover). The renderer lights each corner by the slope across its
/// neighbours, so a corner next to the dug-out apron, below a wall, is lit
/// as if it leaned into the dip: a sawtooth of dark and bright cells along
/// each wall.
const BENT_DEGREES: f64 = 20.0;
/// Pieces each side a holed cell's soil is cut into, so it can bend over
/// the box behind the headwall.
const HOLE_PIECES: usize = 4;
const BACKFILL_THICK: f64 = 0.3;
/// Units past a headwall's back Apply grades the fill down to its top.
const BEHIND_HEADWALL: f64 = 4.0;
/// Up to how many units past [`BACKFILL`] the soil layer is painted.
const SOIL_RAGGED: f64 = 1.5;
/// Units apart the holed cells are looked for, twice over.
const BACKFILL_STEP: f64 = 0.5;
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
/// The backfill's soil, as the fill's slope reads, where its material
/// file isn't written yet.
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

    /// The `side`'s headwall and apron seen from above (world X, Z): from
    /// the headwall's back across its ends, out to the apron's far
    /// corners.
    fn soil_outline(&self, side: usize) -> [DVec2; 4] {
        let (at, way, across) = self.mouth(side);
        let beside = self.width / 2.0 + WALL + HEADWALL_PAST;
        let [.., far_right, far_left] = self.apron_outline(side);
        let flat = |p: DVec3| DVec2::new(p.x, p.z);
        [
            flat(at - way * HEADWALL - across * beside),
            flat(at - way * HEADWALL + across * beside),
            far_right,
            far_left,
        ]
    }

    /// Whether world `p` (X, Z) is over one of its wing walls or headwalls.
    fn over_walls(&self, p: DVec2) -> bool {
        let flat = |v: DVec3| DVec2::new(v.x, v.z);
        let beside = self.width / 2.0 + WALL + HEADWALL_PAST;
        [0, 1].into_iter().any(|side| {
            let (at, way, across) = self.mouth(side);
            let rel = p - flat(at);
            let (out_by, aside) = (rel.dot(flat(way)), rel.dot(flat(across)).abs());
            let headwall = (-HEADWALL..=1e-6).contains(&out_by) && aside <= beside;
            headwall
                || HANDS.into_iter().any(|hand| {
                    let (start, dir, outward, long) = self.wing(side, hand);
                    let rel = p - flat(start);
                    let along = rel.dot(flat(dir).normalize());
                    let out = rel.dot(flat(outward).normalize());
                    (0.0..=long).contains(&along) && out.abs() <= WING / 2.0 + 1e-6
                })
        })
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
    for stretch in stretches(line, held, ground, crate::elevation::Clearance::of(path)) {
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
            // Each headwall where the fill's slope comes down to its top
            // at its back, so the fill meets its top rather than lying
            // over it.
            let ends = [0, 1].map(|side| {
                let slope_drop = f.at.y + edge - (bed[side] + head);
                shelf[side] + (slope_drop * f64::from(SKIRT_RUN)).max(0.0) + HEADWALL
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
                Piece {
                    variant: super::CULVERT_SOIL_MATERIAL.to_owned(),
                    ..piece(
                        "CulvertBackfill",
                        backfill(c, side, ground, hole_cell),
                        Material::Sand,
                        BACKFILL_SOIL,
                    )
                },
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

/// The `side`'s backfill: over each of the ground's cells holed round
/// its headwall and wing walls, soil just under where that cell's ground
/// would be drawn, so it carries the ground on to the walls in one piece.
/// Each corner of those cells has one height, shared by every cell round
/// it: the ground's, or, on the apron (where Apply lowered it to the
/// bed), the ground's at the corners next to it off the apron, so the soil
/// meets the walls level rather than sloping down under them. It's kept
/// under the ground Apply grades round the walls, so none shows through
/// a wall's top, and over the box's top behind the headwall, so none
/// hangs across the opening. Texture coordinates are world X and Z in
/// units ([`super::CULVERT_SOIL_MATERIAL`]).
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
    // (and a cell further, for the ring round them Apply holes too)
    let reach = WING + BACKFILL + FINEST_OPENED;
    let beside = c.width / 2.0 + WALL + HEADWALL_PAST;
    let box_top = c.bed[side] + c.rise + SLAB;
    let flat = |out_by: f64, aside: f64| {
        let p = at + way * out_by + across * aside;
        DVec2::new(p.x, p.z)
    };
    // Every holed cell round the walls, found by looking every half
    // `BACKFILL_STEP` over them.
    let (first, widest) = (-HEADWALL - BACKFILL, spread + reach);
    let rows = ((long + reach - first) / BACKFILL_STEP).ceil() as usize * 2;
    let cols = (2.0 * widest / BACKFILL_STEP).ceil() as usize * 2;
    let mut cells: Vec<[DVec2; 4]> = Vec::new();
    for i in 0..=rows {
        for j in 0..=cols {
            let (out_by, aside) = (
                first + i as f64 * BACKFILL_STEP / 2.0,
                j as f64 * BACKFILL_STEP / 2.0 - widest,
            );
            if let Some(cell) = hole_cell(flat(out_by, aside))
                && !cells.iter().any(|c| c[0].distance(cell[0]) < 1e-6)
            {
                cells.push(cell);
            }
        }
    }
    // Each corner's height, the same in every cell it's a corner of.
    let on_apron = |p: DVec2| inside(&outline, p);
    let off_apron = |p: DVec2| (!on_apron(p)).then(|| ground(p)).flatten();
    let height = |cell: &[DVec2; 4], p: DVec2| -> Option<f64> {
        if !on_apron(p) {
            return ground(p).map(|y| y + BACKFILL_OVER_HOLES);
        }
        // The mean of the corners next to it off the apron (along the
        // cell's sides, else across its diagonals).
        let (a, b) = (cell[1] - cell[0], cell[3] - cell[0]);
        for near in [[a, -a, b, -b], [a + b, a - b, b - a, -a - b]] {
            let heights: Vec<f64> = near.iter().filter_map(|&d| off_apron(p + d)).collect();
            if !heights.is_empty() {
                let mean = heights.iter().sum::<f64>() / heights.len() as f64;
                return Some(mean + BACKFILL_OVER_HOLES);
            }
        }
        None
    };
    let lift = |p: DVec3, open: bool| {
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
        let y = if behind || on_face {
            p.y.max(box_top)
        } else {
            p.y
        };
        // No higher than Apply grades the ground round the walls, so
        // none pokes up through a wall's top (but along a side the
        // ground's drawn beyond, where its corners are graded, straight
        // between them as the ground's edge is, so no gap opens under it).
        let over_walls = c.over_walls(DVec2::new(p.x, p.z));
        let cap = capped_at(std::slice::from_ref(c), p.x as f32, p.z as f32)
            .filter(|_| !open || over_walls);
        // (just under it over a wall's top, else just over, as over the
        // ground)
        let lift = if over_walls {
            -UNDER_CAP
        } else {
            BACKFILL_OVER_HOLES
        };
        let y = cap.map_or(y, |cap| y.min(f64::from(cap) + lift));
        DVec3::new(p.x, y, p.z)
    };
    for cell in cells {
        if cell.iter().all(|&p| on_apron(p)) {
            continue;
        }
        let Some(heights) = cell
            .iter()
            .map(|&p| height(&cell, p))
            .collect::<Option<Vec<f64>>>()
        else {
            continue;
        };
        // Bilinear between the corners (in order round the cell), so its
        // sides are straight between them as the cells' round it are.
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
        // Which of its sides (from corner k to the next) the ground's
        // drawn beyond, not another holed cell's soil, and whether a
        // point of it is on one.
        let middle = (cell[0] + cell[2]) / 2.0;
        let open: [bool; 4] = std::array::from_fn(|k| {
            let side_middle = (cell[k] + cell[(k + 1) % 4]) / 2.0;
            hole_cell(side_middle * 2.0 - middle).is_none()
        });
        let (a, b) = (cell[1] - cell[0], cell[3] - cell[0]);
        let on_open = |p: DVec3| {
            let rel = DVec2::new(p.x, p.z) - cell[0];
            let (u, v) = (
                rel.dot(a) / a.length_squared(),
                rel.dot(b) / b.length_squared(),
            );
            let near = |x: f64, to: f64| (x - to).abs() < 1e-6;
            (open[0] && near(v, 0.0))
                || (open[1] && near(u, 1.0))
                || (open[2] && near(v, 1.0))
                || (open[3] && near(u, 0.0))
        };
        // Each corner lit as the renderer lights the ground's (by the
        // slope across its neighbours), so the soil and the ground round
        // it shade alike where they meet, with no outline of cells.
        let surface = |p: DVec2| height(&cell, p).map(|y| lift(DVec3::new(p.x, y, p.y), false).y);
        let lit: Option<Vec<DVec3>> = cell
            .iter()
            .map(|&p| {
                let along = |d: DVec2| -> Option<f64> {
                    Some((surface(p + d)? - surface(p - d)?) / (2.0 * d.length()))
                };
                let (ga, gb) = (along(a)?, along(b)?);
                let slope = a.normalize() * ga + b.normalize() * gb;
                Some(DVec3::new(-slope.x, 1.0, -slope.y).normalize())
            })
            .collect();
        let (edge_a, edge_b) = (a, b);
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
                        // Down from its edges along the apron's outline
                        // (where it's cut, not at a cell's side), so
                        // looking under it over the apron finds soil.
                        let on_outline =
                            |p: DVec3| outline_distance(&outline, DVec2::new(p.x, p.z)) < 1e-6;
                        let lifted: Vec<DVec3> =
                            part.iter().map(|&p| lift(p, on_open(p))).collect();
                        let centre = lifted.iter().copied().sum::<DVec3>() / lifted.len() as f64;
                        for k in 0..part.len() {
                            let (p, q) = (part[k], part[(k + 1) % part.len()]);
                            if !(on_outline(p) && on_outline(q) && on_outline((p + q) / 2.0)) {
                                continue;
                            }
                            // (only past the headwall's face: never across
                            // the mouth)
                            let middle = (p + q) / 2.0 - at;
                            if middle.dot(way) < HEADWALL {
                                continue;
                            }
                            let (p, q) = (lifted[k], lifted[(k + 1) % part.len()]);
                            let low =
                                |v: DVec3| DVec3::new(v.x, v.y.min(at.y) - BACKFILL_THICK, v.z);
                            let toward = (p + q) / 2.0 - centre;
                            shapes::facing(
                                &mut body,
                                &[p, q, low(q), low(p)],
                                DVec3::new(toward.x, 0.0, toward.z),
                            );
                        }
                        hull.extend(lifted.iter().copied());
                        let first = body.positions.len();
                        shapes::upward(&mut body, &lifted);
                        if let Some(lit) = &lit {
                            for (position, normal) in body.positions[first..]
                                .iter()
                                .zip(&mut body.normals[first..])
                            {
                                let rel =
                                    DVec2::new(f64::from(position[0]), f64::from(position[2]))
                                        - cell[0];
                                let (u, v) = (
                                    (rel.dot(edge_a) / edge_a.length_squared()).clamp(0.0, 1.0),
                                    (rel.dot(edge_b) / edge_b.length_squared()).clamp(0.0, 1.0),
                                );
                                let blend = (lit[0] * ((1.0 - u) * (1.0 - v))
                                    + lit[1] * (u * (1.0 - v))
                                    + lit[2] * (u * v)
                                    + lit[3] * ((1.0 - u) * v))
                                    .normalize();
                                *normal = [blend.x as f32, blend.y as f32, blend.z as f32];
                            }
                        }
                    }
                }
            }
        }
        // Down from each side the ground's drawn beyond (not another
        // holed cell's), as the soil's just under the ground's edge
        // there and the sky under the terrain would show between.
        for k in 0..4 {
            if !open[k] {
                continue;
            }
            let side_middle = (cell[k] + cell[(k + 1) % 4]) / 2.0;
            let along = |t: f64| match k {
                0 => point(t, 0.0),
                1 => point(1.0, t),
                2 => point(1.0 - t, 1.0),
                _ => point(0.0, 1.0 - t),
            };
            for a in 0..HOLE_PIECES {
                let (mut p, mut q) = (along(a as f64 / n), along((a + 1) as f64 / n));
                let over = |p: DVec3| on_apron(DVec2::new(p.x, p.z));
                // (only its part off the apron, up to the wall's face)
                match (over(p), over(q)) {
                    (true, true) => continue,
                    (true, false) => p = edge_of_apron(q, p, over),
                    (false, true) => q = edge_of_apron(p, q, over),
                    (false, false) => {}
                }
                let (p, q) = (lift(p, true), lift(q, true));
                let down = DVec3::Y * BACKFILL_THICK;
                let toward = (middle - side_middle).normalize_or_zero();
                shapes::facing(
                    &mut body,
                    &[p, q, q - down, p - down],
                    DVec3::new(toward.x, 0.0, toward.y),
                );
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
    // Its texture lies as the ground's does, a unit to a unit.
    body.uvs = body.positions.iter().map(|p| [p[0], p[2]]).collect();
    body
}

/// The point between `off` and `on` (off and on the apron, by `over`)
/// where the apron's edge is, to within a thousandth of a unit.
fn edge_of_apron(off: DVec3, on: DVec3, over: impl Fn(DVec3) -> bool) -> DVec3 {
    let (mut off, mut on) = (off, on);
    while off.distance(on) > 1e-3 {
        let middle = (off + on) / 2.0;
        if over(middle) {
            on = middle;
        } else {
            off = middle;
        }
    }
    on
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
    // Behind each headwall, rising 1 in [`SKIRT_RUN`] from its top, out
    // to `BEHIND_HEADWALL` past its back.
    let behind = culverts.iter().flat_map(|c| {
        [0, 1].into_iter().filter_map(move |side| {
            let (at, way, across) = c.mouth(side);
            let rel = p - flat(at);
            let back = -rel.dot(flat(way)) - HEADWALL;
            let aside = rel.dot(flat(across)).abs();
            let beside = c.width / 2.0 + WALL + HEADWALL_PAST;
            let away = DVec2::new(back.max(0.0), (aside - beside).max(0.0)).length();
            // (Just under its top there, and on the fill's line by the
            // end, so the level ground beside the road isn't lowered.)
            let under = 0.05 * (1.0 - away / BEHIND_HEADWALL);
            (back > -HEADWALL - 1e-4 && away <= BEHIND_HEADWALL)
                .then(|| c.bed[side] + c.head() - under + away / f64::from(SKIRT_RUN))
        })
    });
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
    caps.chain(behind).reduce(f64::min).map(|y| y as f32)
}

/// Whether the ground at world (`x`, `z`) is painted in the culverts'
/// soil layer: within [`BACKFILL`] of a culvert's walls and headwalls
/// (and over its aprons), out a little further here and there by a roll
/// of the spot, so the edge isn't a straight line.
pub(crate) fn soil_at(culverts: &[Culvert], x: f32, z: f32) -> bool {
    let p = DVec2::new(f64::from(x), f64::from(z));
    let reach = WING + BACKFILL + SOIL_RAGGED * f64::from(crate::paths::spot_roll(Vec2::new(x, z)));
    culverts.iter().any(|c| {
        [0, 1].into_iter().any(|side| {
            let outline = c.soil_outline(side);
            inside(&outline, p) || outline_distance(&outline, p) <= reach
        })
    })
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
            // Every cell near the mouth and the apron, a cell over, and
            // two more for the ring whose light the dig bends.
            let spread = c.width / 2.0 + c.apron_long() * FLARE_DEGREES.to_radians().tan();
            let corners = [
                at - way * (HEADWALL + 4.0 * step) - across * (spread + 4.0 * step),
                at - way * (HEADWALL + 4.0 * step) + across * (spread + 4.0 * step),
                at + way * (c.apron_long() + 4.0 * step) - across * (spread + 4.0 * step),
                at + way * (c.apron_long() + 4.0 * step) + across * (spread + 4.0 * step),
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
    // And the cells round them whose drawn light the dig bends.
    if step <= FINEST_OPENED {
        let near_walls = |cx: usize, cz: usize| {
            let centre = placement.to_world_xz(data, Vec2::new(cx as f32 + 0.5, cz as f32 + 0.5));
            let centre = DVec2::new(f64::from(centre.x), f64::from(centre.y));
            culverts.iter().any(|c| {
                [0, 1]
                    .into_iter()
                    .any(|side| outline_distance(&c.apron_outline(side), centre) <= 4.5 * step)
            })
        };
        for cz in rect.z0..rect.z1.saturating_sub(1) {
            for cx in rect.x0..rect.x1.saturating_sub(1) {
                if !data.is_hole(cx, cz)
                    && near_walls(cx, cz)
                    && bent_light(data, placement, cx, cz) > BENT_DEGREES
                {
                    cells.push(cz * size_x + cx);
                }
            }
        }
    }
    cells.sort_unstable();
    cells.dedup();
    let holes = data.holes_mut_in(rect);
    for &cell in &cells {
        holes[cell] = true;
    }
    cells.len()
}

/// The most degrees the ground's drawn light bends at any corner of cell
/// (`cx`, `cz`) of `data` (placed by `placement`) from the cell's own
/// triangles there: the renderer lights a corner by the slope across its
/// neighbours (`Placement::normal`), the cell is drawn flat between its
/// corners, split from (x, z+1) to (x+1, z).
fn bent_light(data: &TerrainData, placement: &Placement, cx: usize, cz: usize) -> f64 {
    let cell = placement.cell_size(data);
    let at = |x: usize, z: usize| {
        let y = data.height(x as isize, z as isize) * placement.size.y;
        DVec3::new(
            x as f64 * f64::from(cell.x),
            f64::from(y),
            z as f64 * f64::from(cell.y),
        )
    };
    let (a, b, c, d) = (
        at(cx, cz),
        at(cx, cz + 1),
        at(cx + 1, cz),
        at(cx + 1, cz + 1),
    );
    // Each triangle's upward normal.
    let up = |p: DVec3, q: DVec3, r: DVec3| {
        let n = (q - p).cross(r - p).normalize_or_zero();
        if n.y < 0.0 { -n } else { n }
    };
    let (first, second) = (up(a, b, c), up(b, d, c));
    let bend = |x: usize, z: usize, faces: &[DVec3]| {
        let lit = placement.normal(data, x, z).as_dvec3();
        faces
            .iter()
            .map(|f| f.dot(lit).clamp(-1.0, 1.0).acos().to_degrees())
            .fold(0.0, f64::max)
    };
    [
        bend(cx, cz, &[first]),
        bend(cx, cz + 1, &[first, second]),
        bend(cx + 1, cz, &[first, second]),
        bend(cx + 1, cz + 1, &[second]),
    ]
    .into_iter()
    .fold(0.0, f64::max)
}

/// How far `p` is from the convex `outline`'s nearest edge.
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
