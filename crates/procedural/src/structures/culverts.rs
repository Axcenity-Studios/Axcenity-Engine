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
//! before Apply and after, and Apply ([`lower_mouths`], [`hole_mouths`])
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
/// The apron: how thick, and its cutoff wall at the far edge, how deep
/// under the apron and how thick.
const APRON: f64 = 0.25 * M;
const CUTOFF: f64 = 0.6 * M;
const CUTOFF_THICK: f64 = 0.3 * M;
/// How far the apron's top stands over the bed found at the toe, and how
/// far under it Apply lowers the ground between the wing walls.
const BED_ABOVE: f64 = 0.03 * M;
const LOWERED: f64 = 0.05 * M;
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
}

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

    /// Units out from the road's line Apply reaches to lower its aprons:
    /// past the farther apron's far edge.
    pub(crate) fn reach(&self) -> f64 {
        self.ends[0].max(self.ends[1]) + self.apron_long() + 1.0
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
                    toe(ground, f, 1.0, shelf[0], top)?,
                    toe(ground, f, -1.0, shelf[1], top)?,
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
        let mut taken: Vec<f64> = Vec::new();
        for k in candidates {
            if found.len() + taken.len() >= MOST {
                break;
            }
            if taken.iter().any(|&t| (t - run[k].along).abs() < APART) {
                continue;
            }
            taken.push(run[k].along);
            let f = run[k];
            let bed = beds[k].unwrap().map(|b| b + BED_ABOVE);
            let room = f.at.y - ROAD_BURY - COVER - SLAB - bed[0].max(bed[1]);
            let rise = ((room / RISE_STEP).floor() * RISE_STEP).clamp(LOWEST_RISE, HIGHEST_RISE);
            let width = (rise * WIDTH_PER_RISE / RISE_STEP).round() * RISE_STEP;
            let head = rise + SLAB + HEADWALL_ABOVE;
            // Each headwall where the fill's slope comes down to its top.
            let ends = [0, 1].map(|side| {
                let slope_drop = f.at.y + edge - (bed[side] + head);
                (shelf[side] + slope_drop * f64::from(SKIRT_RUN)).max(shelf[side] + HEADWALL)
            });
            found.push(Culvert {
                middle: f.at,
                out: f.right,
                bed,
                rise,
                width,
                ends,
            });
        }
    }
    found
}

/// The ground at the foot of the fill's slope `sign` (1 right, -1 left)
/// of `frame`: walking out from `shelf`, the first ground not under the
/// slope down from `top`. Before Apply that's where the slope would meet
/// the ground; after it, the same ground just past the filled slope.
fn toe(
    ground: &impl Fn(DVec2) -> Option<f64>,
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
        let g = ground(DVec2::new(p.x, p.z))?;
        if g > slope + ON_SLOPE {
            return Some(g);
        }
        last = Some(g);
        out_by += 1.0;
    }
    last
}

/// Lays each of `culverts` into `out`.
pub(crate) fn lay(culverts: &[Culvert], out: &mut Vec<Piece>) {
    let concrete = |name, body| piece(name, body, Material::Concrete, CULVERT_CONCRETE);
    for c in culverts {
        put(out, concrete("CulvertBarrels", barrel(c)));
        for side in [0, 1] {
            put(out, concrete("CulvertHeadwalls", headwall(c, side)));
            put(out, concrete("CulvertWingWalls", wing_walls(c, side)));
            put(out, concrete("CulvertAprons", apron(c, side)));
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

/// The `side`'s headwall: round the box's mouth, a jamb each side and a
/// band over it, down to the apron's foot.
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
    ] {
        shapes::add(&mut body, loft(&frames, &[section.clone(), section], 0.0));
    }
    body
}

/// The `side`'s two wing walls: from the headwall's ends at the box's
/// sides, flaring out as far as the apron, their tops coming down with
/// the fill's slope.
fn wing_walls(c: &Culvert, side: usize) -> Body {
    let (at, way, across) = c.mouth(side);
    let flare = FLARE_DEGREES.to_radians();
    let long = c.apron_long() / flare.cos();
    let mut body = Body::default();
    for hand in [1.0, -1.0] {
        let start = at + across * (hand * (c.width / 2.0 + WING / 2.0));
        let dir = (way * flare.cos() + across * (hand * flare.sin())).normalize();
        let steps = 4;
        let frames: Vec<Frame> = (0..=steps)
            .map(|k| {
                let t = long * k as f64 / steps as f64;
                Frame {
                    at: start + dir * t,
                    way: dir,
                    right: right_of(dir),
                    along: t,
                }
            })
            .collect();
        let sections: Vec<Vec<DVec2>> = frames
            .iter()
            .map(|f| {
                let out_along = f.along * flare.cos();
                let top = (c.head() - out_along / f64::from(SKIRT_RUN)).max(WING_END);
                rect(-WING / 2.0, WING / 2.0, -APRON, top)
            })
            .collect();
        shapes::add(&mut body, loft(&frames, &sections, 0.0));
    }
    body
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

/// Whether world (`x`, `z`) is on one of `culverts`' aprons, and if so
/// the height Apply lowers the ground there to: just under the apron's
/// top, so the apron shows and water runs out over it.
pub(crate) fn lowered_at(culverts: &[Culvert], x: f32, z: f32) -> Option<f32> {
    let p = DVec2::new(f64::from(x), f64::from(z));
    culverts.iter().find_map(|c| {
        [0, 1].into_iter().find_map(|side| {
            inside(&c.apron_outline(side), p).then(|| (c.bed[side] - LOWERED) as f32)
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

/// Holes `data`'s cells (placed by `placement`) across each of
/// `culverts`' mouths, where the ground steps from the fill over the box
/// down to the apron and would close it. Returns how many cells it holed.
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
    let mut cells = Vec::new();
    let mut rect: Option<SampleRect> = None;
    for c in culverts {
        for side in [0, 1] {
            let (at, way, across) = c.mouth(side);
            let reach = (c.width / 2.0 + HEADWALL + 2.0 * step) as f32;
            let (x, z) = (at.x as f32, at.z as f32);
            let low = placement.to_grid(data, x - reach, z - reach);
            let high = placement.to_grid(data, x + reach, z + reach);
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
            for cz in z0..=z1 {
                for cx in x0..=x1 {
                    let centre =
                        placement.to_world_xz(data, Vec2::new(cx as f32 + 0.5, cz as f32 + 0.5));
                    let off =
                        DVec3::new(f64::from(centre.x) - at.x, 0.0, f64::from(centre.y) - at.z);
                    let out_by = off.dot(way);
                    if out_by < -HEADWALL - step
                        || out_by > step / 2.0
                        || off.dot(across).abs() > c.width / 2.0 + step / 2.0
                    {
                        continue;
                    }
                    let highest = [(0, 0), (1, 0), (0, 1), (1, 1)]
                        .iter()
                        .map(|&(dx, dz)| data.heights()[(cz + dz) * size_x + cx + dx])
                        .fold(f32::NEG_INFINITY, f32::max);
                    if f64::from(placement.world_y(highest)) > open_top && !data.is_hole(cx, cz) {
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
