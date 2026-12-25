//! A roof's covering surface, for whatever lays a covering on it
//! (shingles, seams, tiles): each face's triangles on the roof's top,
//! with the line its courses run along, and the lines where faces meet.
//!
//! [`roof_faces`] gives every face of a pitched roof (gable, hip and the
//! shapes built like them, `roof_shapes.rs`), its eaves' overhang
//! included, a shed's slope and a flat roof's top; [`roof_lines`] gives
//! its eaves, ridges, hips, valleys, rakes and the bends of a gambrel or
//! mansard, all on the plan, made from the same faces `roof_blocks` uses.

use super::roof_creases::{Creases, Kind};
use super::roof_shapes::is_upright;
use super::roofs::{Pitched, Roof, RoofShape, pitched, roof_base, straightened};
use super::*;

/// What a roof face is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FaceKind {
    /// A sloping face the covering lies on.
    Slope,
    /// A gable's upright wall, under the roof.
    GableEnd,
    /// A flat roof's top.
    Flat,
}

/// One triangle of a roof's surface, on the plan.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RoofFace {
    /// On the roof's top surface (a gable end's on its wall's face).
    pub corners: [Vec3; 3],
    pub kind: FaceKind,
    /// The edge of the roof's outline whose slope it's on.
    pub edge: usize,
    /// The foot of the band of slope it's in: the line courses run along.
    /// An eave's overhang shares its slope's line, its points below it.
    pub eave: [Vec3; 2],
    /// Straight up the face (water runs the other way).
    pub up_slope: Vec3,
    /// Out of the face, upwards.
    pub normal: Vec3,
    /// How far up the surface `eave` already is from the slope's real
    /// foot: 0 for a plain slope, a gambrel's or mansard's lower band's
    /// slant length for its upper band.
    pub climbed: f32,
}

/// What a line of a roof is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LineKind {
    /// The eaves' outer edge.
    Eave,
    /// A level line two slopes meet at, bending down both ways.
    Ridge,
    /// A sloping line two slopes meet at, bending down both ways.
    Hip,
    /// Two slopes meeting in an inside corner.
    Valley,
    /// A slope's edge over a gable end.
    Rake,
    /// Where a gambrel's or mansard's slope bends.
    Break,
}

/// One line of a roof, on its top, on the plan.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RoofLine {
    pub a: Vec3,
    pub b: Vec3,
    pub kind: LineKind,
}

/// One pitched roof over one outline, worked out as `roof_blocks` does.
struct Worked {
    pitch: Pitched,
    /// The height of the roof's top over the walls' outer faces.
    top: f32,
    /// How far the top is over the slopes' underside line, upright.
    lift: f32,
}

fn worked(plan: &Plan, outline: &[Vec2], roof: &Roof, base: f32) -> Worked {
    let half = plan.settings.wall_thickness / 2.0;
    let pitch = pitched(outline, roof, half);
    let rise = pitch.profile.rise_at(0.0);
    let thickness = roof.thickness.max(0.05);
    let lift = thickness * (1.0 + rise * rise).sqrt();
    Worked {
        top: base + lift,
        lift,
        pitch,
    }
}

impl Worked {
    fn on_top(&self, (p, t): (Vec2, f32)) -> Vec3 {
        Vec3::new(p.x, self.top + self.pitch.profile.height(t), p.y)
    }

    fn creases(&self, overhang: f32) -> Creases<'_> {
        Creases {
            outer: &self.pitch.outer,
            ends: &self.pitch.ends,
            faces: &self.pitch.faces,
            profile: &self.pitch.profile,
            top: self.top,
            overhang,
            speeds: &self.pitch.speeds,
        }
    }

    /// Edge `edge`'s inward normal on the plan.
    fn inward(&self, edge: usize) -> Vec2 {
        let outer = &self.pitch.outer;
        let n = outer.len();
        (outer[(edge + 1) % n] - outer[edge])
            .normalize_or_zero()
            .perp()
    }

    /// The plane of edge `edge`'s slope that the roof is on `at` (in `t`)
    /// in: its foot line on the roof's top (where its height band, or the
    /// stage its edge moves at, starts), its direction up, and how far up
    /// the surface its foot already is (the edge's sloping stretches
    /// below; a stretch where it stood still is a gable's, not the
    /// slope's).
    fn band(&self, edge: usize, at: f32) -> ([Vec3; 2], Vec3, f32) {
        let Pitched {
            outer,
            profile,
            stages,
            ..
        } = &self.pitch;
        let n = outer.len();
        let last_start = |starts: &mut dyn Iterator<Item = f32>| {
            starts.filter(|&s| s <= at + 1e-4).fold(0.0, f32::max)
        };
        let band_from = last_start(&mut profile.bands.iter().map(|b| b.0));
        let stage_from = last_start(&mut stages.iter().map(|s| s.0));
        let from = band_from.max(stage_from);
        // Every time the edge's speed or the rise changes, up to `from`.
        let mut cuts: Vec<f32> = profile
            .bands
            .iter()
            .map(|b| b.0)
            .chain(stages.iter().map(|s| s.0))
            .filter(|&c| c > 0.0 && c < from)
            .collect();
        cuts.push(0.0);
        cuts.push(from);
        cuts.sort_by(f32::total_cmp);
        cuts.dedup_by(|a, b| (*a - *b).abs() < 1e-5);
        let speed_at = |t: f32| {
            stages
                .iter()
                .rev()
                .find(|s| s.0 <= t + 1e-4)
                .map_or(stages[0].1[edge], |s| s.1[edge])
        };
        // How far the edge has moved in by `from`, and how far up its
        // slope has climbed.
        let (mut moved, mut climbed) = (0.0, 0.0);
        for pair in cuts.windows(2) {
            let (start, end) = (pair[0], pair[1]);
            let (speed, rise) = (speed_at(start), profile.rise_at(start));
            moved += speed * (end - start);
            if speed > 1e-4 {
                climbed += (end - start) * (speed * speed + rise * rise).sqrt();
            }
        }
        let speed = speed_at(at);
        let inward = self.inward(edge);
        let foot = |p: Vec2| self.on_top((p + inward * moved, from));
        let eave = [foot(outer[edge]), foot(outer[(edge + 1) % n])];
        let rise = profile.rise_at(at);
        let up = Vec3::new(inward.x * speed, rise, inward.y * speed).normalize_or_zero();
        (eave, up, climbed)
    }

    /// The faces over this outline, its eaves reaching `overhang` out.
    fn faces(&self, overhang: f32, out: &mut Vec<RoofFace>) {
        let Pitched {
            outer,
            ends,
            faces,
            speeds,
            ..
        } = &self.pitch;
        let n = outer.len();
        for &(corners, edge) in faces {
            if is_upright(&corners) {
                // Its foot is its lowest side.
                let points = corners.map(|(p, t)| self.on_top((p, t)) - Vec3::Y * self.lift);
                let mut sorted = points;
                sorted.sort_by(|a, b| a.y.total_cmp(&b.y));
                let side = (sorted[1] - sorted[0]).normalize_or_zero();
                let inward = self.inward(edge);
                let normal = -Vec3::new(inward.x, 0.0, inward.y);
                out.push(RoofFace {
                    corners: points,
                    kind: FaceKind::GableEnd,
                    edge,
                    eave: [sorted[0], sorted[0] + side],
                    up_slope: Vec3::Y,
                    normal,
                    climbed: 0.0,
                });
                continue;
            }
            let middle = (corners[0].1 + corners[1].1 + corners[2].1) / 3.0;
            let (eave, up_slope, climbed) = self.band(edge, middle);
            out.push(RoofFace {
                corners: corners.map(|c| self.on_top(c)),
                kind: FaceKind::Slope,
                edge,
                eave,
                up_slope,
                normal: normal_of(eave, up_slope),
                climbed,
            });
        }
        if overhang <= 0.01 {
            return;
        }
        // The eaves: each slope run on down by the overhang (in `t`),
        // with the mitred corner between two slopes shared out.
        let o = overhang;
        for i in (0..n).filter(|&i| !ends[i]) {
            let (eave, up_slope, _) = self.band(i, 0.0);
            let normal = normal_of(eave, up_slope);
            let face = |corners: [Vec3; 3]| RoofFace {
                corners,
                kind: FaceKind::Slope,
                edge: i,
                eave,
                up_slope,
                normal,
                climbed: 0.0,
            };
            let (a, b) = (outer[i], outer[(i + 1) % n]);
            let inward = self.inward(i);
            let low = |p: Vec2| self.on_top((p - inward * o * speeds[i], -o));
            let (ta, tb) = (self.on_top((a, 0.0)), self.on_top((b, 0.0)));
            out.push(face([ta, tb, low(b)]));
            out.push(face([ta, low(b), low(a)]));
            let next = (i + 1) % n;
            if ends[next] {
                continue;
            }
            let next_inward = self.inward(next);
            if inward.perp_dot(next_inward) <= 1e-4 {
                continue;
            }
            let miter =
                b - super::roofs::velocity((inward, speeds[i]), (next_inward, speeds[next])) * o;
            let miter = self.on_top((miter, -o));
            out.push(face([tb, low(b), miter]));
            let (eave, up_slope, _) = self.band(next, 0.0);
            out.push(RoofFace {
                corners: [
                    tb,
                    miter,
                    self.on_top((b - next_inward * o * speeds[next], -o)),
                ],
                kind: FaceKind::Slope,
                edge: next,
                eave,
                up_slope,
                normal: normal_of(eave, up_slope),
                climbed: 0.0,
            });
        }
    }

    /// The lines over this outline, its eaves reaching `overhang` out.
    fn lines(&self, overhang: f32, out: &mut Vec<RoofLine>) {
        for (a, b, kind) in self.creases(overhang).lines() {
            let kind = match kind {
                Kind::Ridge if (a.y - b.y).abs() < 0.01 => LineKind::Ridge,
                Kind::Ridge => LineKind::Hip,
                Kind::Valley => LineKind::Valley,
                Kind::Rake(_) => LineKind::Rake,
            };
            out.push(RoofLine { a, b, kind });
        }
        let Pitched {
            outer,
            ends,
            faces,
            speeds,
            profile,
            ..
        } = &self.pitch;
        let n = outer.len();
        // Where the bands meet: the sides of a slope's triangles lying
        // at a break's time.
        for at in profile.breaks() {
            for (corners, _) in faces.iter().filter(|(c, _)| !is_upright(c)) {
                for k in 0..3 {
                    let (p, q) = (corners[k], corners[(k + 1) % 3]);
                    if (p.1 - at).abs() < 1e-3
                        && (q.1 - at).abs() < 1e-3
                        && p.0.distance(q.0) > 0.01
                    {
                        let (a, b) = (self.on_top(p), self.on_top(q));
                        let seen = out.iter().any(|l| {
                            l.kind == LineKind::Break
                                && ((l.a.distance(a) < 0.01 && l.b.distance(b) < 0.01)
                                    || (l.a.distance(b) < 0.01 && l.b.distance(a) < 0.01))
                        });
                        if !seen {
                            out.push(RoofLine {
                                a,
                                b,
                                kind: LineKind::Break,
                            });
                        }
                    }
                }
            }
        }
        // The eaves' outer edge.
        let o = overhang.max(0.0);
        let corner = |i: usize| {
            let next = (i + 1) % n;
            let p = outer[next]
                - super::roofs::velocity(
                    (self.inward(i), speeds[i]),
                    (self.inward(next), speeds[next]),
                ) * o;
            self.on_top((p, -o))
        };
        for i in (0..n).filter(|&i| !ends[i]) {
            let before = (i + n - 1) % n;
            let a = if ends[before] {
                self.on_top((outer[i] - self.inward(i) * o * speeds[i], -o))
            } else {
                corner(before)
            };
            let next = (i + 1) % n;
            let b = if ends[next] {
                self.on_top((outer[next] - self.inward(i) * o * speeds[i], -o))
            } else {
                corner(i)
            };
            out.push(RoofLine {
                a,
                b,
                kind: LineKind::Eave,
            });
        }
    }
}

/// Out of a face whose courses run along `eave` and which climbs
/// `up_slope`, upwards.
fn normal_of(eave: [Vec3; 2], up_slope: Vec3) -> Vec3 {
    let along = (eave[1] - eave[0]).normalize_or_zero();
    let normal = along.cross(up_slope).normalize_or_zero();
    if normal.y < 0.0 { -normal } else { normal }
}

/// Every face of `roof`'s surface over `outlines` (the walls' middle
/// lines, as `roof_blocks` takes them), on the plan.
pub fn roof_faces(plan: &Plan, outlines: &[Vec<Vec2>], roof: &Roof) -> Vec<RoofFace> {
    let base = roof_base(plan, outlines, roof);
    let half = plan.settings.wall_thickness / 2.0;
    let mut out = Vec::new();
    for outline in outlines {
        let outline = straightened(outline);
        if outline.len() < 3 {
            continue;
        }
        match roof.shape {
            RoofShape::Flat | RoofShape::Shed => {
                // One face: a shed's slope (from its low side, as
                // `roof_blocks` builds it) or a flat roof's top (inside
                // its parapet, if it has one).
                let over = if roof.shape == RoofShape::Flat && roof.parapet > 0.01 {
                    shrink(&outline, half)
                } else {
                    shrink(&outline, -(half + roof.overhang))
                };
                let n = outline.len();
                let low = (0..n)
                    .max_by(|&a, &b| {
                        let length = |i: usize| outline[(i + 1) % n].distance(outline[i]);
                        length(a).total_cmp(&length(b))
                    })
                    .unwrap_or(0);
                let d = (outline[(low + 1) % n] - outline[low]).normalize_or_zero();
                let thickness = roof.thickness.max(0.05);
                let flat = roof.shape == RoofShape::Flat;
                let across = outline
                    .iter()
                    .map(|&p| (p - outline[low]).dot(d.perp()) + 2.0 * half)
                    .fold(0.0, f32::max);
                let rise = if flat {
                    0.0
                } else if roof.height > 0.0 && across > 0.01 {
                    roof.height / across
                } else {
                    roof.pitch.tan()
                };
                let lift = if flat {
                    thickness
                } else {
                    thickness * (1.0 + rise * rise).sqrt()
                };
                let at = |p: Vec2| {
                    let inwards = (p - outline[low]).dot(d.perp()) + half;
                    Vec3::new(p.x, base + inwards * rise + lift, p.y)
                };
                let foot = outline[low] - d.perp() * (half + roof.overhang);
                let eave = [at(foot), at(foot + d)];
                let up_slope = Vec3::new(d.perp().x, rise, d.perp().y).normalize_or_zero();
                for [a, b, c] in triangulate(&over) {
                    out.push(RoofFace {
                        corners: [at(a), at(b), at(c)],
                        kind: if flat {
                            FaceKind::Flat
                        } else {
                            FaceKind::Slope
                        },
                        edge: low,
                        eave,
                        up_slope,
                        normal: normal_of(eave, up_slope),
                        climbed: 0.0,
                    });
                }
            }
            _ => worked(plan, &outline, roof, base).faces(roof.overhang, &mut out),
        }
    }
    out
}

/// Every line of `roof`'s surface over `outlines`: its eaves' edge,
/// ridges, hips, valleys, rakes and bends, on the plan. None for a flat
/// or shed roof.
pub fn roof_lines(plan: &Plan, outlines: &[Vec<Vec2>], roof: &Roof) -> Vec<RoofLine> {
    if matches!(roof.shape, RoofShape::Flat | RoofShape::Shed) {
        return Vec::new();
    }
    let base = roof_base(plan, outlines, roof);
    let mut out = Vec::new();
    for outline in outlines {
        let outline = straightened(outline);
        if outline.len() < 3 {
            continue;
        }
        worked(plan, &outline, roof, base).lines(roof.overhang, &mut out);
    }
    out
}
