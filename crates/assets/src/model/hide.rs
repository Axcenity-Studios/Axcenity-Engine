//! A model with some of its triangles left out: how a body's hidden
//! regions are made, and a garment's cloth under another garment
//! (`hidden.rs`, CO9 and ADR-0045).

use std::collections::HashMap;

use glam::{Mat3, Vec3};

use super::{Model, Primitive, new_key};

impl Model {
    /// A copy without the triangles `hide` says to leave out (it is given
    /// the middle of each triangle's texture coordinates; a primitive
    /// without them keeps every triangle), at every level of detail. The
    /// corners, shapes and skeleton are this model's; its key and its
    /// primitives' keys are new.
    pub fn without_triangles(&self, hide: &dyn Fn([f32; 2]) -> bool) -> Model {
        self.without(&|primitive| by_middle(primitive, hide))
    }

    /// A copy without the triangles that lie under another garment: those
    /// whose three corners are all over skin `covered` names (it is given
    /// each corner's [`Primitive::skin_uvs`]; a primitive without them
    /// is kept as it is), at every level of detail.
    ///
    /// A triangle with a corner out from under the cover stays, so the
    /// cloth still reaches the cover's edge; its covered corners **sink**
    /// `sink` metres (of the model's file; it is given each corner's place
    /// in the file and its skin coordinates) toward the body, against
    /// their normals, so what is left of it dives under the garment over
    /// it and doesn't stand through that garment's hem (a waistband
    /// thicker than the shirt worn over it). Only a skinned model's
    /// corners sink (the file's metres are known from its skeleton's
    /// fit).
    ///
    /// `worn` names the blend shapes the garment is worn with at full
    /// weight (its `Tucked_In` when it is tucked in): a corner's place is
    /// read with them, as it is drawn.
    pub fn without_covered(
        &self,
        covered: &dyn Fn([f32; 2]) -> bool,
        sink: &dyn Fn(Vec3, [f32; 2]) -> f32,
        worn: &[&str],
    ) -> Model {
        // A place and a normal in the fitted space back in the file's,
        // and a move in the file's in the fitted space.
        let fit = self
            .rig
            .as_ref()
            .map(|rig| (rig.fit, Mat3::from_mat4(rig.fit)));
        let worn: Vec<u16> = (0..self.morph_targets.len())
            .filter(|&k| worn.contains(&self.morph_targets[k].name.as_str()))
            .map(|k| k as u16)
            .collect();
        self.without(&|primitive| {
            by_skin(
                primitive,
                covered,
                fit.map(|fit| (fit, sink, &worn[..])),
                false,
            )
        })
    }

    /// [`without_covered`](Self::without_covered) for a garment that lies
    /// on the skin (the underwear): only the triangles **well** under the
    /// cover go, those none of whose corners is shared with a triangle
    /// that reaches out from under it, and nothing sinks. What is left
    /// then ends a ring of triangles farther under the garment over it,
    /// where its sawtooth edge can't be seen beside that garment's own
    /// edge.
    pub fn without_well_covered(&self, covered: &dyn Fn([f32; 2]) -> bool) -> Model {
        self.without(&|primitive| by_skin(primitive, covered, None, true))
    }

    /// Whether every primitive has skin coordinates ([`Primitive::skin_uvs`]):
    /// a garment fitted by the import has, one made on the body by its
    /// package has none.
    pub fn has_skin_uvs(&self) -> bool {
        self.primitives
            .iter()
            .all(|primitive| primitive.skin_uvs.len() == primitive.positions.len())
    }

    /// A copy whose corners (at every level of detail) take the texture
    /// coordinates of `body`'s corner nearest them at rest as their skin
    /// coordinates, for a garment that has none of its own: what is worn
    /// over it then hides it as it hides a fitted garment. A corner
    /// farther than [`SKIN_REACH`] from the body gets none (not a
    /// number), and is never under a cover. Both models need a skeleton
    /// (their files' spaces are known from its fit); without, the copy is
    /// as this model.
    pub fn with_skin_from(&self, body: &Model) -> Model {
        let (Some(own), Some(_)) = (&self.rig, &body.rig) else {
            return self.without(&|primitive| Kept {
                indices: primitive.indices.clone(),
                positions: None,
            });
        };
        let Some(near) = SkinNear::of(body) else {
            return self.without(&|primitive| Kept {
                indices: primitive.indices.clone(),
                positions: None,
            });
        };
        let nearest = |p: Vec3| near.nearest(p).map_or([f32::NAN; 2], |(_, uv)| uv);
        let from_own = own.fit.inverse();
        fn give(
            primitive: &mut Primitive,
            from_own: glam::Mat4,
            nearest: &dyn Fn(Vec3) -> [f32; 2],
        ) {
            primitive.skin_uvs = primitive
                .positions
                .iter()
                .map(|p| nearest(from_own.transform_point3(Vec3::from(*p))))
                .collect();
            for lod in &mut primitive.lods {
                give(lod, from_own, nearest);
            }
        }
        let mut model = self.without(&|primitive| Kept {
            indices: primitive.indices.clone(),
            positions: None,
        });
        for primitive in &mut model.primitives {
            give(primitive, from_own, &nearest);
        }
        model
    }

    fn without(&self, kept: &dyn Fn(&Primitive) -> Kept) -> Model {
        Model {
            key: new_key(),
            size: self.size,
            center: self.center,
            primitives: self
                .primitives
                .iter()
                .map(|primitive| without(primitive, kept))
                .collect(),
            hull_points: self.hull_points.clone(),
            collision: self.collision.clone(),
            proxy: self.proxy.iter().map(Primitive::shared).collect(),
            warnings: Vec::new(),
            maps_found: Vec::new(),
            rig: self.rig.clone(),
            morph_targets: self.morph_targets.clone(),
            identity_pose: self.identity_pose.clone(),
            drawn_within: self.drawn_within,
        }
    }
}

/// How far from the body a garment's corner still takes the body's
/// texture coordinates ([`Model::with_skin_from`]; metres of the file),
/// and the side of the cells the body's corners are looked up in.
const SKIN_REACH: f32 = 0.09;
const SKIN_CELL: f32 = 0.03;

/// A body's corners in its file's space, in a grid of [`SKIN_CELL`]s, to
/// find the one nearest a point of a garment's file.
pub(crate) struct SkinNear {
    corners: Vec<(Vec3, [f32; 2])>,
    /// Each corner's normal in the file's space, or zero where the body
    /// has none.
    normals: Vec<Vec3>,
    grid: HashMap<[i32; 3], Vec<u32>>,
}

impl SkinNear {
    /// Those of `body`, or None without a skeleton (its file's space is
    /// known from its fit).
    pub(crate) fn of(body: &Model) -> Option<Self> {
        let fit = body.rig.as_ref()?.fit;
        let from_body = fit.inverse();
        // A normal goes back to the file's space by the fit's transpose.
        let turn = Mat3::from_mat4(fit).transpose();
        let mut corners: Vec<(Vec3, [f32; 2])> = Vec::new();
        let mut normals: Vec<Vec3> = Vec::new();
        for primitive in &body.primitives {
            if primitive.uvs.len() != primitive.positions.len() {
                continue;
            }
            let has_normals = primitive.normals.len() == primitive.positions.len();
            for (k, (p, uv)) in primitive.positions.iter().zip(&primitive.uvs).enumerate() {
                corners.push((from_body.transform_point3(Vec3::from(*p)), *uv));
                normals.push(if has_normals {
                    (turn * Vec3::from(primitive.normals[k])).normalize_or_zero()
                } else {
                    Vec3::ZERO
                });
            }
        }
        let mut grid: HashMap<[i32; 3], Vec<u32>> = HashMap::new();
        for (index, (p, _)) in corners.iter().enumerate() {
            grid.entry(Self::cell(*p)).or_default().push(index as u32);
        }
        Some(Self {
            corners,
            normals,
            grid,
        })
    }

    fn cell(p: Vec3) -> [i32; 3] {
        (p / SKIN_CELL).floor().as_ivec3().to_array()
    }

    /// The body's corner nearest `p` (in the files' metres) within
    /// [`SKIN_REACH`]: how far it is, and its texture coordinates.
    pub(crate) fn nearest(&self, p: Vec3) -> Option<(f32, [f32; 2])> {
        self.nearest_corner(p)
            .map(|index| (self.corners[index].0.distance(p), self.corners[index].1))
    }

    /// How far `p` stands off the body (in the files' metres): off the
    /// plane of the nearest corner, along its normal, which is nearer the
    /// skin's own surface than the corner is (a point 4 mm off the skin
    /// can be 6 mm from every corner). Without a normal, the corner's
    /// distance; None past [`SKIN_REACH`].
    pub(crate) fn standoff(&self, p: Vec3) -> Option<f32> {
        self.nearest_corner(p).map(|index| {
            let (at, _) = self.corners[index];
            let normal = self.normals[index];
            if normal == Vec3::ZERO {
                at.distance(p)
            } else {
                (p - at).dot(normal)
            }
        })
    }

    fn nearest_corner(&self, p: Vec3) -> Option<usize> {
        let rings = (SKIN_REACH / SKIN_CELL).ceil() as i32;
        let [x, y, z] = Self::cell(p);
        let mut best: Option<(f32, usize)> = None;
        for dx in -rings..=rings {
            for dy in -rings..=rings {
                for dz in -rings..=rings {
                    let Some(list) = self.grid.get(&[x + dx, y + dy, z + dz]) else {
                        continue;
                    };
                    for &index in list {
                        let (at, _) = self.corners[index as usize];
                        let far = at.distance_squared(p);
                        if far < SKIN_REACH * SKIN_REACH && best.is_none_or(|(b, _)| far < b) {
                            best = Some((far, index as usize));
                        }
                    }
                }
            }
        }
        best.map(|(_, index)| index)
    }
}

/// What is left of a primitive: its triangles, and its corners where
/// they moved (`None`: as they were).
struct Kept {
    indices: Vec<u32>,
    positions: Option<Vec<[f32; 3]>>,
}

/// The triangles of `primitive` whose middle `hide` doesn't name.
fn by_middle(primitive: &Primitive, hide: &dyn Fn([f32; 2]) -> bool) -> Kept {
    if primitive.uvs.len() != primitive.positions.len() {
        return Kept {
            indices: primitive.indices.clone(),
            positions: None,
        };
    }
    let indices = primitive
        .indices
        .chunks_exact(3)
        .filter(|t| {
            let uv = t.iter().fold([0.0f32; 2], |sum, &v| {
                let uv = primitive.uvs[v as usize];
                [sum[0] + uv[0] / 3.0, sum[1] + uv[1] / 3.0]
            });
            !hide(uv)
        })
        .flatten()
        .copied()
        .collect();
    Kept {
        indices,
        positions: None,
    }
}

/// The triangles of `primitive` with a corner over skin `covered`
/// doesn't name, their covered corners sunk (`sink`: the model's fit and
/// how far, in the file's metres).
/// How covered corners sink: the model's fit (and its turn alone), how
/// far each sinks by its place in the file and its skin coordinates, and
/// the blend shapes (by their place in the model) that place is read with.
type Sink<'a> = (
    (glam::Mat4, Mat3),
    &'a dyn Fn(Vec3, [f32; 2]) -> f32,
    &'a [u16],
);

fn by_skin(
    primitive: &Primitive,
    covered: &dyn Fn([f32; 2]) -> bool,
    sink: Option<Sink<'_>>,
    well: bool,
) -> Kept {
    if primitive.skin_uvs.len() != primitive.positions.len() {
        return Kept {
            indices: primitive.indices.clone(),
            positions: None,
        };
    }
    // A corner with no place on the skin (not a number) is under nothing.
    let under: Vec<bool> = primitive
        .skin_uvs
        .iter()
        .map(|uv| uv[0].is_finite() && uv[1].is_finite() && covered(*uv))
        .collect();
    // Well under: no triangle at the corner reaches out from under the
    // cover (corners at one place counted as one, so a seam is no edge).
    let under = if well {
        let place = |v: u32| primitive.positions[v as usize].map(f32::to_bits);
        let mut out: std::collections::HashSet<[u32; 3]> = std::collections::HashSet::new();
        for t in primitive.indices.chunks_exact(3) {
            if !t.iter().all(|&v| under[v as usize]) {
                out.extend(t.iter().map(|&v| place(v)));
            }
        }
        (0..under.len())
            .map(|v| under[v] && !out.contains(&place(v as u32)))
            .collect()
    } else {
        under
    };
    let indices: Vec<u32> = primitive
        .indices
        .chunks_exact(3)
        .filter(|t| !t.iter().all(|&v| under[v as usize]))
        .flatten()
        .copied()
        .collect();
    let positions = sink
        .filter(|_| primitive.normals.len() == primitive.positions.len())
        .map(|((place, fit), sink, worn)| {
            let to_file = place.inverse();
            let mut moved = vec![Vec3::ZERO; primitive.positions.len()];
            for morph in primitive
                .morphs
                .iter()
                .filter(|morph| worn.contains(&morph.target))
            {
                for (&v, by) in morph.corners.iter().zip(&morph.positions) {
                    if let Some(moved) = moved.get_mut(v as usize) {
                        *moved += Vec3::from(*by);
                    }
                }
            }
            let mut positions = primitive.positions.clone();
            let mut sunk = vec![false; positions.len()];
            for &v in &indices {
                let v = v as usize;
                if under[v] && !sunk[v] {
                    sunk[v] = true;
                    let at = to_file.transform_point3(Vec3::from(positions[v]) + moved[v]);
                    let sink = sink(at, primitive.skin_uvs[v]);
                    if sink == 0.0 {
                        continue;
                    }
                    // The normal back in the file's space, and the move
                    // from there in the fitted space.
                    let normal =
                        (fit.transpose() * Vec3::from(primitive.normals[v])).normalize_or_zero();
                    positions[v] = (Vec3::from(positions[v]) - fit * normal * sink).to_array();
                }
            }
            positions
        });
    Kept { indices, positions }
}

/// `primitive` (and its simpler copies) with what `kept` leaves of it.
fn without(primitive: &Primitive, kept: &dyn Fn(&Primitive) -> Kept) -> Primitive {
    let Kept { indices, positions } = kept(primitive);
    Primitive {
        key: new_key(),
        positions: positions.unwrap_or_else(|| primitive.positions.clone()),
        normals: primitive.normals.clone(),
        uvs: primitive.uvs.clone(),
        tangents: primitive.tangents.clone(),
        regions: primitive.regions.clone(),
        skin_uvs: primitive.skin_uvs.clone(),
        colors: primitive.colors.clone(),
        indices,
        material: primitive.material.clone(),
        joints: primitive.joints.clone(),
        weights: primitive.weights.clone(),
        morphs: primitive.morphs.clone(),
        anchors: primitive.anchors.clone(),
        strands: primitive.strands.iter().map(Primitive::shared).collect(),
        lods: primitive
            .lods
            .iter()
            .map(|lod| without(lod, kept))
            .collect(),
        clusters: None,
        level: primitive.level,
        object: primitive.object.clone(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::ModelMaterial;

    /// Two triangles side by side: corners 0 to 2, and 1 to 3.
    fn strip(skin_uvs: Vec<[f32; 2]>) -> Model {
        let mut primitive = Primitive::new(
            vec![
                [0.0, 0.0, 0.0],
                [1.0, 0.0, 0.0],
                [0.0, 1.0, 0.0],
                [1.0, 1.0, 0.0],
            ],
            vec![[0.0, 0.0, 1.0]; 4],
            vec![[0.0, 0.0], [1.0, 0.0], [0.0, 1.0], [1.0, 1.0]],
            vec![0, 1, 2, 1, 3, 2],
            ModelMaterial::default(),
        );
        primitive.skin_uvs = skin_uvs;
        Model::from_primitives(vec![primitive]).unwrap()
    }

    /// ADR-0045: a garment's triangle goes only when all its corners lie
    /// over covered skin; one that reaches out from under the cover stays.
    #[test]
    fn a_garment_loses_only_the_triangles_wholly_under_a_cover() {
        // Corners 1, 2 and 3 are over covered skin (u over a half).
        let model = strip(vec![[0.1, 0.5], [0.9, 0.5], [0.8, 0.5], [0.7, 0.5]]);
        let covered = |uv: [f32; 2]| uv[0] > 0.5;
        let left = model.without_covered(&covered, &|_, _| 0.0, &[]);
        assert_eq!(left.primitives[0].indices, vec![0, 1, 2]);
        // The corners are all still there: shapes and weights still fit.
        assert_eq!(left.primitives[0].positions, model.primitives[0].positions);
        assert_eq!(left.primitives[0].skin_uvs, model.primitives[0].skin_uvs);
    }

    /// Underwear loses only what is well under the cover: a triangle that
    /// touches one reaching out from under it stays.
    #[test]
    fn a_garment_on_the_skin_keeps_a_ring_of_triangles_at_the_cover_s_edge() {
        let model = strip(vec![[0.1, 0.5], [0.9, 0.5], [0.8, 0.5], [0.7, 0.5]]);
        let covered = |uv: [f32; 2]| uv[0] > 0.5;
        // The second triangle is wholly covered, and shares two corners
        // with the first, which is not.
        let left = model.without_well_covered(&covered);
        assert_eq!(left.primitives[0].indices, model.primitives[0].indices);
        assert_eq!(left.primitives[0].positions, model.primitives[0].positions);
        // Wholly covered, both go.
        let none = model.without_well_covered(&|_| true);
        assert!(none.primitives[0].indices.is_empty());
    }

    /// A model without skin coordinates isn't a fitted garment: nothing
    /// of it is left out.
    #[test]
    fn a_model_without_skin_coordinates_keeps_every_triangle() {
        let model = strip(Vec::new());
        let left = model.without_covered(&|_| true, &|_, _| 0.015, &[]);
        assert_eq!(left.primitives[0].indices, model.primitives[0].indices);
    }

    /// A garment made on the body by its package has no skin coordinates:
    /// each corner borrows those of the body's corner nearest it at rest,
    /// in the files' own spaces (the two models are fitted to different
    /// boxes), and what is worn over it then hides it.
    #[test]
    fn a_garment_without_skin_coordinates_borrows_the_body_s() {
        let rigged = |mut model: Model, fit: glam::Mat4| {
            model.rig = Some(std::sync::Arc::new(crate::Rig {
                bones: Vec::new(),
                joints: Vec::new(),
                fit,
            }));
            model
        };
        let corners = [
            [0.0, 0.0, 0.0],
            [10.0, 0.0, 0.0],
            [0.0, 10.0, 0.0],
            [10.0, 10.0, 0.0],
        ];
        // The body: the strip, its file ten times the fitted size.
        let body_fit = glam::Mat4::from_scale(Vec3::splat(0.1));
        let mut body = strip(Vec::new());
        for (p, at) in body.primitives[0].positions.iter_mut().zip(corners) {
            *p = body_fit.transform_point3(Vec3::from(at)).to_array();
        }
        let body = rigged(body, body_fit);
        // The garment: the same strip in the file, a hair off the body,
        // fitted to a box of its own.
        let fit = glam::Mat4::from_translation(Vec3::new(0.5, 0.0, 0.0))
            * glam::Mat4::from_scale(Vec3::splat(0.05));
        let mut garment = strip(Vec::new());
        for (p, at) in garment.primitives[0].positions.iter_mut().zip(corners) {
            let off = Vec3::from(at) + Vec3::new(0.0, 0.0, 0.01);
            *p = fit.transform_point3(off).to_array();
        }
        let garment = rigged(garment, fit);
        assert!(!garment.has_skin_uvs());
        let worn = garment.with_skin_from(&body);
        assert!(worn.has_skin_uvs());
        assert_eq!(
            worn.primitives[0].skin_uvs,
            vec![[0.0, 0.0], [1.0, 0.0], [0.0, 1.0], [1.0, 1.0]]
        );
        // Under a cover over the right half of the skin, the triangle
        // wholly there goes.
        let left = worn.without_covered(&|uv| uv[0] + uv[1] > 0.9, &|_, _| 0.0, &[]);
        assert_eq!(left.primitives[0].indices, vec![0, 1, 2]);

        // A corner far from any skin has no place on it, and stays.
        let mut far = strip(Vec::new());
        for p in &mut far.primitives[0].positions {
            p[2] = 50.0;
        }
        let far = rigged(far, glam::Mat4::IDENTITY).with_skin_from(&body);
        assert!(far.primitives[0].skin_uvs.iter().all(|uv| uv[0].is_nan()));
        let kept = far.without_covered(&|_| true, &|_, _| 0.0, &[]);
        assert_eq!(kept.primitives[0].indices, far.primitives[0].indices);
    }

    /// A covered corner sinks as far as the model's `sink` says for its
    /// place in the file: the nearest corner of a body four millimetres
    /// under it lets it sink two (`SINK_CLEAR` in `hidden.rs`), and none
    /// within reach lets it sink the whole way.
    #[test]
    fn a_covered_corner_sinks_no_deeper_than_its_place_allows() {
        let rigged = |mut model: Model| {
            model.rig = Some(std::sync::Arc::new(crate::Rig {
                bones: Vec::new(),
                joints: Vec::new(),
                fit: glam::Mat4::IDENTITY,
            }));
            model
        };
        let body = rigged(strip(Vec::new()));
        let near = SkinNear::of(&body).unwrap();
        let corner = Vec3::from(body.primitives[0].positions[0]);
        let (off, _) = near.nearest(corner + Vec3::Z * 0.004).unwrap();
        assert!((off - 0.004).abs() < 1e-6);
        assert!(near.nearest(corner + Vec3::Z).is_none());
        // Off the skin's plane: 4 mm out and 6 mm along it is 4 mm off,
        // though 7.2 mm from the corner.
        let beside = corner + Vec3::Z * 0.004 + Vec3::Y * 0.006;
        let flat = near.standoff(beside).unwrap();
        assert!((flat - 0.004).abs() < 1e-5, "{flat}");

        let mut garment = rigged(strip(vec![[0.1, 0.5], [0.9, 0.5], [0.8, 0.5], [0.7, 0.5]]));
        for p in &mut garment.primitives[0].positions {
            p[2] += 0.004;
        }
        let sink = |at: Vec3, _: [f32; 2]| {
            near.standoff(at)
                .map_or(0.015, |off| (off - 0.002).clamp(0.0, 0.015))
        };
        let left = garment.without_covered(&|uv| uv[0] > 0.5, &sink, &[]);
        // Corners 1 and 2 are covered and in the triangle that stays.
        let under =
            |v: usize| left.primitives[0].positions[v][2] - body.primitives[0].positions[v][2];
        for v in [1, 2] {
            assert!((under(v) - 0.002).abs() < 1e-5, "{}", under(v));
        }
        assert!((under(0) - 0.004).abs() < 1e-6);

        // Worn with a shape that brings them 1 mm in (a top's `Tucked_In`),
        // they sink from where the shape puts them: drawn with it, they
        // lie 2 mm off the body all the same.
        garment.morph_targets = vec![crate::model::MorphTarget {
            name: "Tucked_In".to_owned(),
            default_weight: 0.0,
        }];
        garment.primitives[0].morphs = vec![crate::model::PrimitiveMorph {
            target: 0,
            corners: vec![1, 2],
            positions: vec![[0.0, 0.0, -0.001]; 2],
            normals: vec![[0.0; 3]; 2],
        }];
        let left = garment.without_covered(&|uv| uv[0] > 0.5, &sink, &["Tucked_In"]);
        let under =
            |v: usize| left.primitives[0].positions[v][2] - body.primitives[0].positions[v][2];
        for v in [1, 2] {
            assert!((under(v) - 0.001 - 0.002).abs() < 1e-5, "{}", under(v));
        }
    }

    /// The body's triangles go by their middles, as before.
    #[test]
    fn a_body_loses_the_triangles_whose_middles_are_hidden() {
        let model = strip(Vec::new());
        // The second triangle's middle is at u = 2/3.
        let left = model.without_triangles(&|uv| uv[0] > 0.5);
        assert_eq!(left.primitives[0].indices, vec![0, 1, 2]);
    }
}
