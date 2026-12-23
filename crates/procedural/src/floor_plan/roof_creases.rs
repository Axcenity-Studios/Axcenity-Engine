//! Where a hip or gable roof's slopes meet (world building, roof
//! details): a cap along each ridge and hip, metal flashing down each
//! valley, and a rake board up each gable's edge, each a profile swept
//! along the line (`sweeps.rs`).
//!
//! The lines come from the roof's faces ([`slopes`](super::slopes)): an
//! edge two faces share is a crease. It's a ridge or hip where the roof
//! is the lower of the two faces' planes beside it (it bends down both
//! ways), a valley where it's the higher, and a rake where a slope meets
//! a gable end.

use axcenity_mesh_edit::profile::{Moulding, Sweep};
use glam::{DVec2, DVec3};

use super::roofs::Roof;
use super::*;

/// Corners closer than this are one.
const SAME: f32 = 1e-3;
/// Units a ridge cap reaches down each side, and how thick it is.
const CAP: (f32, f32) = (0.4, 0.08);
/// Units a valley's flashing reaches up each side, and how thick it is.
const FLASHING: (f32, f32) = (0.7, 0.03);

/// What a crease is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Kind {
    /// A ridge or a hip: the roof bends down on both sides.
    Ridge,
    Valley,
    /// A slope's edge over a gable end (whose edge of the outline).
    Rake(usize),
}

/// One line where two faces meet: its ends on the plan with how far in
/// they are, what it is, and the slope it's an edge of.
struct Crease {
    ends: [(Vec2, f32); 2],
    kind: Kind,
    face: usize,
}

/// A gable or hip roof's faces over `outer` (its slopes' foot at the
/// walls' outer faces, gable ends grown out by the rake), which edges
/// are gable `ends`, how much it rises per unit in, the height of its top
/// over `outer` (`top`) and how far its eaves reach.
pub(super) struct Creases<'a> {
    pub outer: &'a [Vec2],
    pub ends: &'a [bool],
    pub faces: &'a [Slope],
    pub rise: f32,
    pub top: f32,
    pub overhang: f32,
}

impl Creases<'_> {
    /// Inward normal of edge `i` of the outline.
    fn normal(&self, i: usize) -> Vec2 {
        let n = self.outer.len();
        (self.outer[(i + 1) % n] - self.outer[i])
            .normalize_or_zero()
            .perp()
    }

    /// How far in from edge `i`'s line `p` is: how high edge `i`'s slope
    /// is there, in units of slope.
    fn inwards(&self, i: usize, p: Vec2) -> f32 {
        (p - self.outer[i]).dot(self.normal(i))
    }

    /// The point on the roof's top `p` (on the plan) `inwards` in.
    fn on_top(&self, (p, inwards): (Vec2, f32)) -> Vec3 {
        Vec3::new(p.x, self.top + inwards * self.rise, p.y)
    }

    /// Every edge two faces share, each once.
    fn creases(&self) -> Vec<Crease> {
        let same = |a: Vec2, b: Vec2| a.distance(b) < SAME;
        let sides =
            |corners: &[(Vec2, f32); 3]| [0, 1, 2].map(|k| (corners[k], corners[(k + 1) % 3]));
        let mut out = Vec::new();
        for (i, (corners, face)) in self.faces.iter().enumerate() {
            for (a, b) in sides(corners) {
                if a.0.distance(b.0) < 0.01 {
                    continue;
                }
                let other = self.faces[i + 1..].iter().find(|(others, other)| {
                    other != face
                        && sides(others).iter().any(|(c, d)| {
                            (same(a.0, c.0) && same(b.0, d.0)) || (same(a.0, d.0) && same(b.0, c.0))
                        })
                });
                let Some(&(_, other)) = other else { continue };
                let (face, other) = (*face, other);
                let kind = match (self.ends[face], self.ends[other]) {
                    (true, true) => continue,
                    (true, false) => Kind::Rake(face),
                    (false, true) => Kind::Rake(other),
                    (false, false) => {
                        // A step off the crease into this face: the roof
                        // there is this face's plane, the lower of the two
                        // where it bends down, the higher in a valley.
                        let middle = (a.0 + b.0) / 2.0;
                        let centre = (corners[0].0 + corners[1].0 + corners[2].0) / 3.0;
                        let step = middle + (centre - middle).normalize_or_zero() * 0.05;
                        let (here, there) = (self.inwards(face, step), self.inwards(other, step));
                        if (here - there).abs() < 1e-5 {
                            continue;
                        }
                        if here < there {
                            Kind::Ridge
                        } else {
                            Kind::Valley
                        }
                    }
                };
                let slope = if self.ends[face] { other } else { face };
                out.push(Crease {
                    ends: [a, b],
                    kind,
                    face: slope,
                });
            }
        }
        out
    }

    /// How steeply edge `face`'s slope falls away from the line `a` to
    /// `b` (on the roof's top), seen along the line: rise over run across
    /// a profile swept along it.
    fn fall(&self, face: usize, a: Vec3, b: Vec3) -> f64 {
        let along = (b - a).normalize_or_zero().as_dvec3();
        let n = self.normal(face).as_dvec2() * self.rise as f64;
        let normal = DVec3::new(-n.x, 1.0, -n.y).normalize();
        // The profile's X (level, square to the line) and Y.
        let x = along.cross(DVec3::Y).normalize_or_zero();
        let y = x.cross(along);
        let trace = along.cross(normal);
        let (across, up) = (trace.dot(x), trace.dot(y));
        if across.abs() < 1e-6 {
            return self.rise as f64;
        }
        (up / across).abs().min(6.0)
    }

    /// The caps, flashing and rake boards `roof` asks for, in `out`;
    /// caps drawn as `look` (the roof's own).
    pub fn blocks(&self, out: &mut Vec<Block>, plan: &Plan, roof: &Roof, look: &Look) {
        if !(roof.ridge_caps || roof.flashing || roof.fascia || roof.gable_accent.is_some()) {
            return;
        }
        let creases = self.creases();
        // Joined into runs, each with how steeply its first stretch's
        // slope falls away from it.
        let runs = |kind: Kind| -> Vec<(Vec<Vec3>, bool, f64)> {
            let chosen: Vec<&Crease> = creases.iter().filter(|c| c.kind == kind).collect();
            let lines: Vec<(Vec3, Vec3)> = chosen
                .iter()
                .map(|c| (self.on_top(c.ends[0]), self.on_top(c.ends[1])))
                .collect();
            sweeps::runs(&lines)
                .into_iter()
                .filter(|(points, _)| points.len() >= 2)
                .map(|(points, closed)| {
                    let (a, b) = (points[0], points[1]);
                    let fall = chosen
                        .iter()
                        .zip(&lines)
                        .find(|(_, (p, q))| {
                            (p.distance(a) < 0.01 && q.distance(b) < 0.01)
                                || (p.distance(b) < 0.01 && q.distance(a) < 0.01)
                        })
                        .map_or(self.rise as f64, |(c, _)| self.fall(c.face, a, b));
                    (points, closed, fall)
                })
                .collect()
        };
        let how = |closed: bool| Sweep {
            closed,
            ..sweeps::open()
        };
        if roof.ridge_caps {
            for (points, closed, fall) in runs(Kind::Ridge) {
                // A shallow upside-down V on the crease, its wings lying
                // on the slopes.
                let (w, t) = (CAP.0 as f64, CAP.1 as f64);
                let drop = w * fall;
                let cap = [
                    (0.0, 0.0),
                    (w, -drop),
                    (w, -drop + t),
                    (0.0, t),
                    (-w, -drop + t),
                    (-w, -drop),
                ]
                .map(|(x, y)| DVec2::new(x, y));
                let path: Vec<Vec3> = points.iter().map(|p| *p + Vec3::Y * 0.005).collect();
                out.extend(sweeps::swept("RidgeCap", &cap, &path, &how(closed), look));
            }
        }
        if roof.flashing {
            // Painted to match the roof.
            let metal = part(Material::Metal, roof.color, 0.0);
            for (points, closed, fall) in runs(Kind::Valley) {
                // A V lying in the valley, its wings up the slopes.
                let (w, t) = (FLASHING.0 as f64, FLASHING.1 as f64);
                let lift = w * fall;
                let sheet = [
                    (0.0, 0.0),
                    (w, lift),
                    (w, lift + t),
                    (0.0, t),
                    (-w, lift + t),
                    (-w, lift),
                ]
                .map(|(x, y)| DVec2::new(x, y));
                let path: Vec<Vec3> = points.iter().map(|p| *p + Vec3::Y * 0.005).collect();
                out.extend(sweeps::swept(
                    "Flashing",
                    &sheet,
                    &path,
                    &how(closed),
                    &metal,
                ));
            }
        }
        if roof.fascia {
            self.rake_boards(out, plan, &creases);
        }
        let peaks = self.gable_peaks(roof.fascia, roof.thickness);
        gable_accents::gable_accent_blocks(out, roof, &peaks);
    }

    /// A board up each gable's edge and down the other side, in from the
    /// eaves' edge at each foot: the fascia's profile hung from the
    /// roof's top, out over the gable.
    fn rake_boards(&self, out: &mut Vec<Block>, plan: &Plan, creases: &[Crease]) {
        let n = self.outer.len();
        let trim = part(Material::SmoothPlastic, plan.settings.trim_color, 0.0);
        let fascia = sweeps::profile_of(Moulding::Fascia);
        for edge in (0..n).filter(|&i| self.ends[i]) {
            let start = self.outer[edge];
            let d = (self.outer[(edge + 1) % n] - start).normalize_or_zero();
            // Its corners along the edge, in order.
            let mut points: Vec<(Vec2, f32)> = creases
                .iter()
                .filter(|c| c.kind == Kind::Rake(edge))
                .flat_map(|c| c.ends)
                .collect();
            points.sort_by(|a, b| (a.0 - start).dot(d).total_cmp(&(b.0 - start).dot(d)));
            points.dedup_by(|a, b| a.0.distance(b.0) < 0.01);
            if points.len() < 2 {
                continue;
            }
            // On down the eaves' end to their edge, where an eave meets it,
            // cut there upright to butt against the back of the eave's
            // fascia (which runs on past it, `roof_edges`).
            let o = self.overhang;
            let (mut start_cut, mut end_cut) = (None, None);
            if o > 0.01 {
                let before = (edge + n - 1) % n;
                if !self.ends[before] {
                    points.insert(0, (points[0].0 - self.normal(before) * o, -o));
                    start_cut = Some(self.normal(before));
                }
                let after = (edge + 1) % n;
                if !self.ends[after] {
                    let last = points[points.len() - 1].0;
                    points.push((last - self.normal(after) * o, -o));
                    end_cut = Some(self.normal(after));
                }
            }
            let path: Vec<Vec3> = points.into_iter().map(|p| self.on_top(p)).collect();
            let last = path.len() - 1;
            let flat = |cut: Option<Vec2>, square: Vec3| {
                cut.map_or(square, |c| Vec3::new(c.x, 0.0, c.y)).as_dvec3()
            };
            // Along the edge as the outline goes, outward is the path's
            // left (as along the eaves).
            let how = Sweep {
                flip: true,
                ends: Some([
                    flat(start_cut, path[1] - path[0]),
                    flat(end_cut, path[last] - path[last - 1]),
                ]),
                ..sweeps::open()
            };
            out.extend(sweeps::swept("Rake", &fascia, &path, &how, &trim));
        }
    }
}

impl Creases<'_> {
    /// The peak of each gable, for the ornaments there
    /// (`gable_accents.rs`): where its rake boards (or, with `fascia`
    /// off, the roof slab `thickness` thick) meet over the ridge, on the
    /// underside, in the gable's edge plane.
    pub(super) fn gable_peaks(&self, fascia: bool, thickness: f32) -> Vec<gable_accents::Peak> {
        let n = self.outer.len();
        let creases = self.creases();
        let pitch = self.rise.atan();
        (0..n)
            .filter(|&i| self.ends[i])
            .filter_map(|edge| {
                let start = self.outer[edge];
                let along = (self.outer[(edge + 1) % n] - start).normalize_or_zero();
                let points: Vec<(Vec2, f32)> = creases
                    .iter()
                    .filter(|c| c.kind == Kind::Rake(edge))
                    .flat_map(|c| c.ends)
                    .collect();
                let peak = points.iter().copied().max_by(|a, b| a.1.total_cmp(&b.1))?;
                let reach = |p: &(Vec2, f32)| (p.0 - start).dot(along);
                let (low, high) = points.iter().fold((f32::MAX, f32::MIN), |(lo, hi), p| {
                    (lo.min(reach(p)), hi.max(reach(p)))
                });
                let width = high - low;
                if width < 0.5 || peak.1 < 0.05 {
                    return None;
                }
                let top = self.on_top(peak);
                let apex = Vec3::new(
                    top.x,
                    gable_accents::under_rake(top.y, pitch, fascia, thickness),
                    top.z,
                );
                Some(gable_accents::Peak {
                    apex,
                    along,
                    width,
                    pitch,
                })
            })
            .collect()
    }
}
