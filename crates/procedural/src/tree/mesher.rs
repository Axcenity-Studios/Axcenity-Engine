//! Limbs as tubes: rings of corners along each center line, turned from
//! ring to ring by the smallest rotation (so a limb's texture doesn't twist
//! as it bends), closed at the tip. The trunk's base is its own finer mesh
//! with root buttresses and bark relief (foliage plan T2), and each simpler
//! copy is meshed from the same limbs with fewer rings and corners, so
//! nothing moves at the switch.

use glam::{Quat, Vec2, Vec3, Vec4};

use super::recipe::{LodDetail, MeshDetail, TreeRecipe};
use super::skeleton::{Skeleton, Stem};
use crate::rng::Rng;

/// Triangles with their corners: one primitive's worth.
#[derive(Clone, Debug, Default)]
pub struct TreeMesh {
    pub positions: Vec<[f32; 3]>,
    /// One per position, one unit long.
    pub normals: Vec<[f32; 3]>,
    /// One per position: U around the limb (whole repeats, so the seam
    /// meets itself), V along it in copies of the bark's texture, running
    /// on from the parent's.
    pub uvs: Vec<[f32; 2]>,
    /// One per position: the direction U grows, and 1 in `w` (V grows
    /// along `cross(normal, tangent)`, toward the limb's tip).
    pub tangents: Vec<[f32; 4]>,
    /// Three per triangle, counter-clockwise seen from outside.
    pub indices: Vec<u32>,
    /// Leaves only, one per position: out of the crown there (`xyz`) and
    /// how much sky reaches it (`w`, 0 to 1); empty for bark.
    pub crown: Vec<[f32; 4]>,
    /// Bark only, one per position: how weathered the bark is there, 0 to 1
    /// ([`super::Bark::weathering`]); empty for leaves.
    pub weathering: Vec<f32>,
    /// One per position: the packed colour the renderer's foliage shading
    /// and wind read (`R` occlusion, `G` sway, `B` flutter, `A` weathering
    /// or the cluster's shade; `paint.rs`).
    pub colors: Vec<[f32; 4]>,
    /// Bark only, one per position: the limb (index into the skeleton's
    /// stems) the corner belongs to.
    pub(super) limbs: Vec<u32>,
}

impl TreeMesh {
    pub fn triangles(&self) -> usize {
        self.indices.len() / 3
    }

    /// A bark corner, its weathering left for [`weather`] (below 0).
    fn push(&mut self, position: Vec3, normal: Vec3, uv: [f32; 2], tangent: Vec3) {
        self.push_weathered(position, normal, uv, tangent, -1.0);
    }

    fn push_weathered(
        &mut self,
        position: Vec3,
        normal: Vec3,
        uv: [f32; 2],
        tangent: Vec3,
        weathering: f32,
    ) {
        self.positions.push(position.to_array());
        self.normals.push(normal.to_array());
        self.uvs.push(uv);
        self.tangents.push([tangent.x, tangent.y, tangent.z, 1.0]);
        self.weathering.push(weathering);
    }

    /// Adds `other`'s corners and triangles to these.
    pub(super) fn append(&mut self, other: &TreeMesh) {
        let first = self.positions.len() as u32;
        self.positions.extend_from_slice(&other.positions);
        self.normals.extend_from_slice(&other.normals);
        self.uvs.extend_from_slice(&other.uvs);
        self.tangents.extend_from_slice(&other.tangents);
        self.crown.extend_from_slice(&other.crown);
        self.weathering.extend_from_slice(&other.weathering);
        self.colors.extend_from_slice(&other.colors);
        self.limbs.extend_from_slice(&other.limbs);
        self.indices
            .extend(other.indices.iter().map(|&i| first + i));
    }

    /// The mesh split where `sides` (one per corner) crosses 0: what is at
    /// or below it, then what is above. A triangle with corners on both
    /// sides is cut along the line between them, each corner there
    /// blended from the edge's two ends, so the cut follows `sides`
    /// smoothly instead of going round whole triangles.
    pub(super) fn cut(&self, sides: &[f32]) -> (TreeMesh, TreeMesh) {
        let mut halves = [Half::default(), Half::default()];
        for corners in self.indices.chunks_exact(3) {
            let corners = [corners[0], corners[1], corners[2]];
            let up = corners.map(|c| sides[c as usize] > 0.0);
            if up[0] == up[1] && up[1] == up[2] {
                halves[up[0] as usize].triangle(self, corners.map(Corner::Old));
                continue;
            }
            // Turned so the corner alone on its side comes first; the
            // order (and so the winding) is kept.
            let alone = (0..3).find(|&i| up[i] != up[(i + 1) % 3] && up[i] != up[(i + 2) % 3]);
            let alone = alone.unwrap_or(0);
            let [a, b, c] = [0, 1, 2].map(|k| corners[(alone + k) % 3]);
            let crossing = |from: u32, to: u32| {
                let (s0, s1) = (sides[from as usize], sides[to as usize]);
                Corner::Edge(from, to, (s0 / (s0 - s1)).clamp(0.0, 1.0))
            };
            let (ab, ac) = (crossing(a, b), crossing(a, c));
            let lone = up[alone] as usize;
            halves[lone].triangle(self, [Corner::Old(a), ab, ac]);
            halves[1 - lone].triangle(self, [ab, Corner::Old(b), Corner::Old(c)]);
            halves[1 - lone].triangle(self, [ab, Corner::Old(c), ac]);
        }
        let [below, above] = halves;
        (below.mesh, above.mesh)
    }

    /// Joins `rings` rings of `ring` corners each (the last repeating the
    /// first, for the texture's seam), starting at corner `first`.
    fn strip(&mut self, first: u32, rings: u32, ring: u32) {
        for k in 0..rings.saturating_sub(1) {
            for j in 0..ring - 1 {
                let a = first + k * ring + j;
                let b = a + 1;
                let d = a + ring;
                let c = d + 1;
                self.indices.extend_from_slice(&[a, b, d, b, c, d]);
            }
        }
    }
}

/// One copy of the tree: the trunk's base (empty when the recipe gives it
/// none), the rest of the bark, and the leaves.
#[derive(Clone, Debug, Default)]
pub struct TreeLevel {
    pub base: TreeMesh,
    pub bark: TreeMesh,
    /// The bark higher up when it has another look ([`super::Bark::upper`]);
    /// empty when it hasn't.
    pub upper: TreeMesh,
    pub leaves: TreeMesh,
    /// Flowers or berries among the leaves ([`super::Leaves::blossoms`]);
    /// empty when it has none.
    pub blossoms: TreeMesh,
    /// A palm's crown of fronds ([`super::TreeRecipe::fronds`]); empty
    /// when it has none.
    pub fronds: TreeMesh,
}

impl TreeLevel {
    pub fn triangles(&self) -> usize {
        self.base.triangles()
            + self.bark.triangles()
            + self.upper.triangles()
            + self.leaves.triangles()
            + self.blossoms.triangles()
            + self.fronds.triangles()
    }
}

/// How finely one copy is meshed.
#[derive(Clone, Copy, Debug)]
struct Detail {
    /// The least units between two rings (0: every point of the limb), and
    /// between the trunk base's.
    spacing: f32,
    base_spacing: f32,
    /// The share of a ring's corners it keeps.
    radial: f32,
    /// Limbs thinner than this at their start are left out.
    min_radius: f32,
    /// The base's corners as a multiple of the trunk's.
    base_radial: u32,
    /// Whether the base has its relief.
    relief: bool,
    triangles: usize,
}

impl Detail {
    fn full(recipe: &TreeRecipe) -> Self {
        let mesh = &recipe.mesh;
        Self {
            spacing: 0.0,
            base_spacing: 0.0,
            radial: 1.0,
            min_radius: mesh.min_radius,
            base_radial: mesh.base_radial.max(1),
            relief: true,
            triangles: mesh.triangles as usize,
        }
    }

    fn lod(recipe: &TreeRecipe, lod: &LodDetail) -> Self {
        let mesh = &recipe.mesh;
        let spacing = mesh.segment_length.max(0.05) * lod.segment_scale.max(1.0);
        // A base with buttresses keeps enough rings to show them.
        let base_spacing = if lod.base_radial >= 2 {
            (mesh.base_ring_spacing.max(0.05) * lod.segment_scale.max(1.0) * 2.0).min(spacing)
        } else {
            spacing
        };
        Self {
            spacing,
            base_spacing,
            radial: lod.radial_scale.clamp(0.05, 1.0),
            min_radius: mesh.min_radius.max(lod.min_radius),
            base_radial: lod.base_radial.max(1),
            relief: false,
            triangles: lod.triangles as usize,
        }
    }
}

/// How far out a side limb's weld flares onto its parent (the slope of
/// its edge, sideways per unit back along the limb), widest first: a limb
/// whose wide flare would fold tries the next.
const FLARES: [f32; 3] = [0.7, 0.35, 0.0];

/// The simpler copies the renderer can draw.
const MAX_COPIES: usize = 3;

/// How many corners go round a limb that starts `radius` units thick.
pub fn ring_corners(recipe: &TreeRecipe, radius: f32) -> u32 {
    corners(recipe, radius, 1.0)
}

fn corners(recipe: &TreeRecipe, radius: f32, share: f32) -> u32 {
    let mesh = &recipe.mesh;
    let low = mesh.radial_min.max(3);
    let high = ((mesh.radial_max as f32 * share).round() as u32).max(low);
    let wanted =
        (std::f32::consts::TAU * radius * mesh.radial_per_stud.max(0.0) * share).round() as u32;
    wanted.clamp(low, high)
}

/// The bark of every limb in `skeleton`, most detailed first, then each
/// simpler copy, each within its triangle budget (thinner limbs are left
/// out until it fits), at most `share` of the budget. Their leaves are left
/// empty for [`super::leaves`].
pub fn bark_levels(recipe: &TreeRecipe, skeleton: &Skeleton, share: f32) -> Vec<TreeLevel> {
    let frames: Vec<Vec<Vec3>> = skeleton.stems.iter().map(sides).collect();
    let details = std::iter::once(Detail::full(recipe)).chain(
        recipe
            .mesh
            .lods
            .iter()
            .take(MAX_COPIES)
            .map(|lod| Detail::lod(recipe, lod)),
    );
    let mut levels: Vec<TreeLevel> = Vec::new();
    for mut detail in details {
        detail.triangles = (detail.triangles as f32 * share.clamp(0.0, 1.0)) as usize;
        let level = fitted_level(recipe, skeleton, &frames, detail);
        // A copy no simpler than the one before it isn't worth keeping.
        if let Some(before) = levels.last()
            && level.triangles() >= before.triangles()
        {
            break;
        }
        levels.push(level);
    }
    levels
}

/// The bark of the tree's stand-in for far shadows and ray tracing
/// ([`MeshDetail::proxy`]), its leaves left for [`super::leaves`].
pub fn proxy_level(recipe: &TreeRecipe, skeleton: &Skeleton) -> Option<TreeLevel> {
    let proxy = recipe.mesh.proxy.as_ref()?;
    let frames: Vec<Vec<Vec3>> = skeleton.stems.iter().map(sides).collect();
    Some(fitted_level(
        recipe,
        skeleton,
        &frames,
        Detail::lod(recipe, proxy),
    ))
}

/// One copy's bark, meshed with `detail` and made simpler until it fits
/// its triangle budget.
fn fitted_level(
    recipe: &TreeRecipe,
    skeleton: &Skeleton,
    frames: &[Vec<Vec3>],
    mut detail: Detail,
) -> TreeLevel {
    let mut level = mesh_level(recipe, skeleton, frames, detail);
    // Thin limbs go first until it fits, then the base's detail, then
    // rings and corners all over.
    let thickest = skeleton.stems[1..]
        .iter()
        .map(|stem| stem.radii[0])
        .fold(0.0, f32::max);
    for _ in 0..48 {
        if level.triangles() <= detail.triangles {
            break;
        }
        if detail.min_radius <= thickest {
            detail.min_radius = (detail.min_radius * 1.3).max(detail.min_radius + 0.01);
        } else if detail.base_radial > 1 {
            detail.base_radial -= 1;
        } else {
            detail.spacing = detail.spacing.max(recipe.mesh.segment_length.max(0.05)) * 1.5;
            detail.base_spacing = detail.spacing;
            detail.radial *= 0.8;
            if detail.radial < 0.05 {
                break;
            }
        }
        level = mesh_level(recipe, skeleton, frames, detail);
    }
    level
}

fn mesh_level(
    recipe: &TreeRecipe,
    skeleton: &Skeleton,
    frames: &[Vec<Vec3>],
    detail: Detail,
) -> TreeLevel {
    let stems = &skeleton.stems;
    let unions = unions(stems);
    let mut kept = vec![false; stems.len()];
    let mut level = TreeLevel::default();
    for (index, stem) in stems.iter().enumerate() {
        let parent = stem.parent.map(|(parent, _)| parent);
        kept[index] = match parent {
            None => true,
            Some(parent) => kept[parent] && stem.radii[0] >= detail.min_radius,
        };
        if !kept[index] {
            continue;
        }
        let parent_radius = stem
            .parent
            .map(|(parent, t)| stems[parent].at(t).2)
            .unwrap_or(0.0);
        // Where a side limb leaves its parent, its tube is welded onto the
        // parent's surface (not onto a terminal limb, which carries its
        // parent straight on).
        let weld = stem.parent.and_then(|(parent, t)| {
            (t < 0.999).then(|| {
                let (center, axis, _) = stems[parent].at(t);
                let drawn = drawn_radius(&recipe.mesh, stems, parent, t);
                let sides = corners(recipe, stems[parent].radii[0], detail.radial) as f32;
                Weld {
                    center,
                    axis,
                    // Inside the parent's flat faces, so no corner floats.
                    radius: drawn * (std::f32::consts::PI / sides).cos() * 0.98,
                }
            })
        });
        let base_end = if index == 0 { skeleton.base_end } else { 0 };
        // Rings closer than about a radius apart would overlap where the
        // limb bends (a short, thick stub).
        let spacing = detail.spacing.max(stem.radii[0] * 0.75);
        let picks = picks(stem, spacing, detail.base_spacing, base_end);
        let corners = corners(recipe, stem.radii[0], detail.radial) as usize;
        let tube = Tube {
            recipe,
            stem,
            sides: &frames[index],
            corners,
            parent_radius,
            weld,
            unions: &unions[index],
            seam: if base_end > 0 {
                stem.along[base_end]
            } else {
                f32::NEG_INFINITY
            },
            seed: recipe.seed ^ (index as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15),
        };
        if base_end > 0 {
            let split = picks.iter().position(|&k| k == base_end).unwrap_or(0);
            base(
                &tube,
                &picks[..=split],
                &picks[split..],
                &detail,
                &mut level.base,
            );
            tube.mesh(&picks[split..], &mut level.bark);
        } else {
            tube.mesh(&picks, &mut level.bark);
        }
        for mesh in [&mut level.base, &mut level.bark] {
            let new = mesh.positions.len() - mesh.limbs.len();
            mesh.limbs.extend(std::iter::repeat_n(index as u32, new));
        }
    }
    weather(recipe, stems, &mut level.base);
    weather(recipe, stems, &mut level.bark);
    level
}

/// The share of the side limbs (not terminal ones, nor three-cornered
/// twigs) the most detailed copy welds onto their parents rather than
/// burying; `None` when it has none thick enough.
#[cfg(test)]
pub(super) fn welded_share(recipe: &TreeRecipe, skeleton: &Skeleton) -> Option<f32> {
    let stems = &skeleton.stems;
    let frames: Vec<Vec<Vec3>> = stems.iter().map(sides).collect();
    let detail = Detail::full(recipe);
    let (mut side, mut welded) = (0, 0);
    for (index, stem) in stems.iter().enumerate() {
        let Some((parent, t)) = stem.parent else {
            continue;
        };
        let round = corners(recipe, stem.radii[0], detail.radial) as usize;
        if t >= 0.999 || stem.radii[0] < detail.min_radius || round < 4 {
            continue;
        }
        side += 1;
        let (center, axis, _) = stems[parent].at(t);
        let drawn = drawn_radius(&recipe.mesh, stems, parent, t);
        let corners_round = corners(recipe, stems[parent].radii[0], detail.radial) as f32;
        let weld = Weld {
            center,
            axis,
            radius: drawn * (std::f32::consts::PI / corners_round).cos() * 0.98,
        };
        let tube = Tube {
            recipe,
            stem,
            sides: &frames[index],
            corners: round,
            parent_radius: stems[parent].at(t).2,
            weld: Some(weld),
            unions: &[],
            seam: f32::NEG_INFINITY,
            seed: 0,
        };
        let picks = picks(stem, detail.spacing, detail.base_spacing, 0);
        welded += usize::from(tube.welded(weld, &picks).is_some());
    }
    (side > 0).then(|| welded as f32 / side as f32)
}

/// A limb's radius as drawn at `t` along it: its own, widened by its
/// collar near where it leaves its parent ([`Tube::radius`]).
fn drawn_radius(mesh: &MeshDetail, stems: &[Stem], index: usize, t: f32) -> f32 {
    let stem = &stems[index];
    let radius = stem.at(t).2;
    let collar = mesh.collar.max(0.0);
    let Some((parent, at)) = stem.parent else {
        return radius;
    };
    if collar <= 0.0 {
        return radius;
    }
    let outside = (stem.length() * t - stems[parent].at(at).2).max(0.0);
    let reach = (1.5 * stem.radii[0]).max(1e-3);
    radius * (1.0 + collar * (-outside / reach).exp())
}

/// Fills in how weathered the bark is at each corner not yet given one:
/// the recipe's [`super::Bark::weathering`] on the high limbs, fading out
/// below its `weathering_from`; splinters (already given 1) are bare wood.
fn weather(recipe: &TreeRecipe, stems: &[Stem], mesh: &mut TreeMesh) {
    let bark = &recipe.bark;
    let strength = bark.weathering.clamp(0.0, 1.0);
    let height = stems
        .iter()
        .flat_map(|stem| stem.points.iter().map(|p| p.y))
        .fold(1.0f32, f32::max);
    let from = bark.weathering_from.clamp(0.0, 0.99) * height;
    for (weathering, position) in mesh.weathering.iter_mut().zip(&mesh.positions) {
        if *weathering < 0.0 {
            *weathering = strength * smoothstep(from, height, position[1]);
        }
    }
}

/// The parent's surface a side limb is welded onto, as a cylinder round
/// its center line where the limb leaves it.
#[derive(Clone, Copy, Debug)]
struct Weld {
    center: Vec3,
    axis: Vec3,
    radius: f32,
}

impl Weld {
    /// How far `point` is from the parent's center line.
    fn distance(&self, point: Vec3) -> f32 {
        (point - self.center).reject_from(self.axis).length()
    }

    /// Where the segment from `outside` to `inside` first meets the
    /// parent's surface, as a share of the way (`None` if it doesn't).
    fn cross(&self, outside: Vec3, inside: Vec3) -> Option<f32> {
        let a = (outside - self.center).reject_from(self.axis);
        let d = (inside - outside).reject_from(self.axis);
        let (qa, qb, qc) = (
            d.dot(d),
            2.0 * a.dot(d),
            a.dot(a) - self.radius * self.radius,
        );
        if qa < 1e-12 {
            return None;
        }
        let disc = qb * qb - 4.0 * qa * qc;
        if disc < 0.0 {
            return None;
        }
        let s = (-qb - disc.sqrt()) / (2.0 * qa);
        (0.0..=1.0).contains(&s).then_some(s)
    }

    /// The parent's surface normal at `point`.
    fn normal(&self, point: Vec3) -> Vec3 {
        (point - self.center)
            .reject_from(self.axis)
            .normalize_or(self.axis.any_orthonormal_vector())
    }
}

/// The sideways direction of each ring of `stem`, carried along it by the
/// smallest rotation from point to point. Every copy uses the same ones,
/// so its texture sits where the most detailed copy's does.
fn sides(stem: &Stem) -> Vec<Vec3> {
    let mut side = stem.direction(0).any_orthonormal_vector();
    let mut previous = stem.direction(0);
    (0..stem.points.len())
        .map(|k| {
            let direction = stem.direction(k);
            side = (Quat::from_rotation_arc(previous, direction) * side)
                .reject_from(direction)
                .normalize_or(direction.any_orthonormal_vector());
            previous = direction;
            side
        })
        .collect()
}

/// The most a limb turns between two of a copy's rings, in degrees.
const PICK_TURN: f32 = 50.0;

/// The points of `stem` a copy has rings at: its first and last, `keep`
/// (where the trunk's base ends), and between them each point at least
/// `spacing` units on from the last one taken (`base_spacing` up to
/// `keep`), or where the limb has turned more than [`PICK_TURN`] since.
fn picks(stem: &Stem, spacing: f32, base_spacing: f32, keep: usize) -> Vec<usize> {
    let last = stem.points.len() - 1;
    let mut picks = vec![0];
    for k in 1..last {
        let spacing = if k < keep { base_spacing } else { spacing };
        let since = stem.along[k] - stem.along[*picks.last().unwrap()];
        let room = stem.along[last] - stem.along[k];
        // Not so close to the tip that the last segment is a sliver.
        let spaced = since >= spacing * 0.999 && room >= spacing * 0.5;
        // A crooked limb keeps a ring wherever it has turned far since the
        // last one, or the tube between them would fold over.
        // (never rings closer than the limb is thick: they'd overlap)
        let turned = since >= (stem.radii[k] * 2.0).max(spacing * 0.3)
            && room >= spacing * 0.3
            && stem
                .direction(k)
                .angle_between(stem.direction(*picks.last().unwrap()))
                > PICK_TURN.to_radians();
        if k == keep || spaced || turned {
            picks.push(k);
        }
    }
    picks.push(last);
    picks
}

/// One limb's tube in one copy.
struct Tube<'a> {
    recipe: &'a TreeRecipe,
    stem: &'a Stem,
    sides: &'a [Vec3],
    corners: usize,
    parent_radius: f32,
    weld: Option<Weld>,
    /// Where its thick limbs leave it, which it swells out to meet.
    unions: &'a [Union],
    /// Units up it where the trunk's base meets the rest of it: no swell
    /// there, so the two rings still lie on each other.
    seam: f32,
    /// Picks its splinters, when it's broken.
    seed: u64,
}

/// Where a thick limb leaves the one it grows on: how far along the parent,
/// which way the limb heads out from it, and how thick the limb is.
#[derive(Clone, Copy, Debug)]
struct Union {
    along: f32,
    out: Vec3,
    radius: f32,
    /// The parent's own radius there.
    parent: f32,
}

/// A limb at least this share of its parent's radius thick swells its
/// parent out where it leaves ([`unions`]).
const UNION_SHARE: f32 = 0.4;
/// How far the parent swells toward such a limb, as a share of the limb's
/// radius.
const UNION_SWELL: f32 = 0.7;

/// Each limb's [`Union`]s: where its thick limbs leave it. A real fork's
/// wood grows round both arms, so the parent fattens toward a thick limb
/// just under and around where it leaves, rather than the limb being a
/// plain tube pushed into it with a hard crease (Paul's hand test,
/// 2026-12-23).
fn unions(stems: &[Stem]) -> Vec<Vec<Union>> {
    let mut unions = vec![Vec::new(); stems.len()];
    for stem in stems {
        let Some((parent, t)) = stem.parent else {
            continue;
        };
        let (_, axis, parent_radius) = stems[parent].at(t);
        if stem.points.len() < 2 || stem.radii[0] < parent_radius * UNION_SHARE {
            continue;
        }
        let heading = stem.direction(0);
        let Some(out) = (heading - axis * heading.dot(axis)).try_normalize() else {
            continue;
        };
        unions[parent].push(Union {
            along: stems[parent].length() * t,
            out,
            radius: stem.radii[0],
            parent: parent_radius,
        });
    }
    unions
}

impl Tube<'_> {
    fn repeats_around(&self) -> f32 {
        let tile = self.recipe.bark.uv_tile[0].max(0.01);
        (std::f32::consts::TAU * self.stem.radii[0] / tile)
            .round()
            .max(1.0)
    }

    fn v(&self, k: usize) -> f32 {
        (self.stem.v_start + self.stem.along[k] / self.squeeze())
            / self.recipe.bark.uv_tile[1].max(0.01)
    }

    /// How much of the bark's picture is squeezed round the limb: under 1
    /// for a limb thinner than one copy of it is wide, which has the whole
    /// picture round it all the same. The picture runs along such a limb
    /// as much faster, so the bark keeps its proportions (finer on thin
    /// limbs, as on a tree) rather than stretching into streaks.
    fn squeeze(&self) -> f32 {
        let tile = self.recipe.bark.uv_tile[0].max(0.01);
        (std::f32::consts::TAU * self.stem.radii[0] / tile).clamp(0.2, 1.0)
    }

    /// The ring's frame at point `k`: along the limb, sideways, and the
    /// third way round.
    fn frame(&self, k: usize) -> (Vec3, Vec3, Vec3) {
        let direction = self.stem.direction(k);
        let side = self.sides[k];
        (direction, side, direction.cross(side))
    }

    /// The radius drawn at point `k`: the limb's own, widened where it
    /// leaves its parent (the collar), wholly inside the parent and fading
    /// over about one and a half of its radii outside it.
    fn radius(&self, k: usize) -> f32 {
        let stem = self.stem;
        let radius = stem.radii[k];
        let collar = self.recipe.mesh.collar.max(0.0);
        if stem.parent.is_none() || collar <= 0.0 {
            return radius;
        }
        let outside = (stem.along[k] - self.parent_radius).max(0.0);
        let reach = (1.5 * stem.radii[0]).max(1e-3);
        let widened = radius * (1.0 + collar * (-outside / reach).exp());
        // Never wider than the parent it leaves (a limb nearly as thick as
        // its parent would otherwise flare past it).
        widened.min(radius.max(self.parent_radius * 0.95))
    }

    /// How far out its surface swells at `along` units up it, round the
    /// way `out`, to meet the thick limbs leaving it there ([`unions`]):
    /// most just under a limb, toward it, fading over about two and a half
    /// of its own radii below the limb and one above.
    fn swell(&self, along: f32, out: Vec3) -> f32 {
        self.unions
            .iter()
            .map(|union| {
                let toward = out.dot(union.out).max(0.0);
                if toward <= 0.0 {
                    return 0.0;
                }
                let d = (along - union.along) / union.parent.max(1e-4);
                let reach = if d < 0.0 { 2.5 } else { 1.0 };
                let fade = (-(d / reach) * (d / reach)).exp();
                let seam = ((along - self.seam) / union.parent.max(1e-4)).clamp(0.0, 1.0);
                UNION_SWELL * union.radius * toward * toward * fade * seam
            })
            .fold(0.0, f32::max)
    }

    /// How fast the radius shrinks along the limb at the `i`th of `picks`
    /// (which tips the normal toward the tip, as on a cone).
    fn slope(&self, picks: &[usize], i: usize) -> f32 {
        let last = picks.len() - 1;
        let (a, b) = if i == 0 {
            (picks[0], picks[1])
        } else if i == last {
            (picks[last - 1], picks[last])
        } else {
            (picks[i - 1], picks[i + 1])
        };
        let span = (self.stem.along[b] - self.stem.along[a]).max(1e-4);
        ((self.radius(a) - self.radius(b)) / span).clamp(-2.0, 2.0)
    }

    /// The ring at point `k` (the `i`th of `picks`).
    fn ring(&self, picks: &[usize], i: usize) -> Ring {
        let k = picks[i];
        let (direction, side, other) = self.frame(k);
        let radius = self.radius(k);
        let slope = self.slope(picks, i);
        let mut ring = Ring::default();
        let along = self.stem.along[k];
        for j in 0..=self.corners {
            let angle = std::f32::consts::TAU * j as f32 / self.corners as f32;
            let (sin, cos) = angle.sin_cos();
            let out = side * cos + other * sin;
            let swell = self.swell(along, out);
            ring.points
                .push(self.stem.points[k] + out * (radius + swell));
            ring.normals
                .push((out + direction * slope).normalize_or(out));
            ring.tangents
                .push((other * cos - side * sin).normalize_or(other));
            ring.along.push(self.stem.along[k]);
        }
        ring
    }

    /// The rings that weld a side limb onto its parent: one lying on the
    /// parent's surface, flared out round the limb, and one curving from
    /// there onto the limb (a fillet, so the crotch has no hard edge); and
    /// which of `picks` is the first ring wholly outside the parent, where
    /// the limb's own rings carry on. `None` when the limb never leaves its
    /// parent.
    fn welded(&self, weld: Weld, picks: &[usize]) -> Option<(usize, Vec<Ring>)> {
        FLARES
            .iter()
            .find_map(|&flare| self.welded_with(weld, picks, flare))
    }

    fn welded_with(&self, weld: Weld, picks: &[usize], flare: f32) -> Option<(usize, Vec<Ring>)> {
        // A three-cornered twig is too fine to show its join.
        if self.corners < 4 {
            return None;
        }
        let outside = (1..picks.len()).find(|&i| {
            let ring = self.ring(picks, i);
            ring.points
                .iter()
                .all(|&point| weld.distance(point) > weld.radius * 1.03)
        })?;
        let k = picks[outside];
        let (direction, side, other) = self.frame(k);
        let radius = self.radius(k);
        let slope = self.slope(picks, outside);
        let root = self.stem.points[picks[0]];
        let start = self.stem.direction(picks[0]);
        // The flare's inner end, inside the parent: the limb's own radius
        // there, widened by its collar, but never out of the parent.
        let inner = self.radius(picks[0]).min(weld.radius * 0.9);
        let reach = (weld.radius + radius) * 4.0;
        let along = |point: Vec3| (point - root).dot(start).max(0.0);
        let (mut surface, mut fillet) = (Ring::default(), Ring::default());
        for j in 0..=self.corners {
            let angle = std::f32::consts::TAU * j as f32 / self.corners as f32;
            let (sin, cos) = angle.sin_cos();
            let out = side * cos + other * sin;
            let tangent = (other * cos - side * sin).normalize_or(other);
            let on_limb = self.stem.points[k] + out * radius;
            let hit = |towards: Vec3| {
                let end = on_limb + towards * reach;
                weld.cross(on_limb, end).map(|s| on_limb.lerp(end, s))
            };
            // Where the limb's straight side would meet the parent: the
            // corner the fillet rounds off.
            let corner = hit(-direction);
            // The flare's edge on the parent: back along the limb and out
            // from it, so it's always wider than the limb (never folded
            // under it); else the corner itself, else straight in.
            let deep = root + out * inner;
            let on_parent = hit((out * flare - direction).normalize())
                .or(corner)
                .unwrap_or_else(|| on_limb.lerp(deep, weld.cross(on_limb, deep).unwrap_or(1.0)));
            let corner = corner.unwrap_or(on_parent);
            let middle = on_parent * 0.25 + corner * 0.5 + on_limb * 0.25;
            let limb_normal = (out + direction * slope).normalize_or(out);
            let parent_normal = weld.normal(on_parent);
            surface.points.push(on_parent);
            surface.normals.push(parent_normal);
            surface.tangents.push(tangent);
            surface.along.push(along(on_parent));
            fillet.points.push(middle);
            fillet
                .normals
                .push((parent_normal + limb_normal).normalize_or(limb_normal));
            fillet.tangents.push(tangent);
            fillet.along.push(along(middle));
        }
        let rings = vec![surface, fillet];
        // A limb nearly as thick as its parent would wrap its flare round
        // it and fold: seen down the limb, each welded ring must go round
        // it once, corner after corner. Such a limb keeps its plain buried
        // start.
        let center = self.stem.points[k];
        // And each corner must move on along the limb from ring to ring.
        let forward = |p: Vec3| (p - center).dot(direction);
        let backward = (0..=self.corners).any(|j| {
            forward(rings[0].points[j]) >= forward(rings[1].points[j]) - 1e-4
                || forward(rings[1].points[j]) >= -1e-4
        });
        let folds = backward
            || rings.iter().any(|ring| {
                let angle = |p: Vec3| {
                    let d = p - center;
                    d.dot(other).atan2(d.dot(side))
                };
                (0..self.corners).any(|j| {
                    let turn = (angle(ring.points[j + 1]) - angle(ring.points[j]))
                        .rem_euclid(std::f32::consts::TAU);
                    turn <= 0.0 || turn >= std::f32::consts::PI
                })
            });
        if folds {
            return None;
        }
        // Last, the faces the welded rings make must face as their light
        // does (the check the tube's tests make).
        let mut check = rings.clone();
        check.extend((outside..picks.len().min(outside + 2)).map(|i| self.ring(picks, i)));
        smooth_normals(&mut check, self.corners);
        let facing = |a: usize, b: usize, c: usize, ring: [&Ring; 3]| {
            let [pa, pb, pc] = [ring[0].points[a], ring[1].points[b], ring[2].points[c]];
            let face = (pb - pa).cross(pc - pa);
            let normal = ring[0].normals[a] + ring[1].normals[b] + ring[2].normals[c];
            face.length_squared() < 1e-14 || face.dot(normal) > 0.0
        };
        let clean = check[..3].windows(2).all(|pair| {
            let (low, high) = (&pair[0], &pair[1]);
            (0..self.corners).all(|j| {
                facing(j, j + 1, j, [low, low, high]) && facing(j + 1, j + 1, j, [low, high, high])
            })
        });
        clean.then_some((outside, rings))
    }

    /// The tube through the points `picks`, closed at the tip (or ending in
    /// splinters when the limb is broken).
    fn mesh(&self, picks: &[usize], mesh: &mut TreeMesh) {
        if picks.len() < 2 {
            return;
        }
        let corners = self.corners;
        let repeats = self.repeats_around();
        let twist = self.recipe.bark.twist / 360.0;
        let tile = self.recipe.bark.uv_tile[1].max(0.01);
        let mut rings = Vec::new();
        let mut from = 0;
        if let Some(weld) = self.weld {
            if let Some((outside, welded)) = self.welded(weld, picks) {
                rings.extend(welded);
                from = outside;
            } else {
                // Buried instead: from its last ring still wholly inside the
                // parent (the ones before it only fold up unseen).
                from = (0..picks.len() - 1)
                    .rev()
                    .find(|&i| {
                        self.ring(picks, i)
                            .points
                            .iter()
                            .all(|&point| weld.distance(point) < weld.radius)
                    })
                    .unwrap_or(0);
            }
        }
        rings.extend((from..picks.len()).map(|i| self.ring(picks, i)));
        smooth_normals(&mut rings, self.corners);
        let squeeze = self.squeeze();
        let first = mesh.positions.len() as u32;
        for ring in &rings {
            for j in 0..=corners {
                let along = ring.along[j];
                mesh.push(
                    ring.points[j],
                    ring.normals[j],
                    [
                        repeats * (j as f32 / corners as f32 + twist * along),
                        (self.stem.v_start + along / squeeze) / tile,
                    ],
                    ring.tangents[j],
                );
            }
        }
        let ring = corners as u32 + 1;
        mesh.strip(first, rings.len() as u32, ring);
        let last_ring = first + (rings.len() as u32 - 1) * ring;
        let last = *picks.last().unwrap();
        let direction = self.stem.direction(last);
        let tip_radius = self.radius(last);
        let length = self.stem.length();
        let uv = |j: f32, along: f32| {
            [
                repeats * (j + twist * along),
                (self.stem.v_start + along / squeeze) / tile,
            ]
        };
        if self.stem.broken {
            self.splinters(last, last_ring, uv, mesh);
            return;
        }
        // The tip: a point a little past the last ring, fanned to it.
        let tip_index = mesh.positions.len() as u32;
        mesh.push(
            self.stem.points[last] + direction * tip_radius * 0.5,
            direction,
            uv(0.5, length + tip_radius * 0.5),
            direction.any_orthonormal_vector(),
        );
        for j in 0..corners as u32 {
            mesh.indices
                .extend_from_slice(&[last_ring + j, last_ring + j + 1, tip_index]);
        }
    }

    /// A snapped-off end after the ring at point `last` (whose first corner
    /// is `last_ring`): splinters of bare wood of random lengths round the
    /// edge, and a ragged break between them, a little sunk.
    fn splinters(
        &self,
        last: usize,
        last_ring: u32,
        uv: impl Fn(f32, f32) -> [f32; 2],
        mesh: &mut TreeMesh,
    ) {
        let corners = self.corners;
        let (direction, side, other) = self.frame(last);
        let radius = self.radius(last);
        let center = self.stem.points[last];
        let length = self.stem.length();
        let mut rng = Rng::new(self.seed, 0x5B11_7E25);
        let spikes: Vec<(f32, f32)> = (0..corners)
            .map(|_| {
                // Each rises more than it leans in, so the splintered wall
                // still faces out.
                let long = if rng.unit() < 0.35 {
                    rng.range(0.8, 2.5)
                } else {
                    rng.range(0.3, 0.6)
                };
                (long * radius, rng.range(0.1, 0.3))
            })
            .collect();
        // Each splinter stands over its own corner of the last ring, so the
        // strip between them never twists over itself.
        let points: Vec<Vec3> = (0..corners)
            .map(|j| {
                let (long, inward) = spikes[j];
                let below = Vec3::from(mesh.positions[last_ring as usize + j]);
                let out = below - center;
                let out = out - direction * out.dot(direction);
                center + direction * long + out * (1.0 - inward)
            })
            .collect();
        let jagged = mesh.positions.len() as u32;
        for j in 0..=corners {
            let angle = std::f32::consts::TAU * j as f32 / corners as f32;
            let (sin, cos) = angle.sin_cos();
            let out = side * cos + other * sin;
            // Lit by its own shape: round the splinters, crossed with the
            // way from the bark below.
            let below = Vec3::from(mesh.positions[(last_ring as usize) + j]);
            let round = points[(j + 1) % corners] - points[(j + corners - 1) % corners];
            // Leaned on along the limb, as the break's edge faces both ways.
            let normal = (round.cross(points[j % corners] - below).normalize_or(out)
                + direction * 0.6)
                .normalize_or((out + direction).normalize_or(out));
            mesh.push_weathered(
                points[j % corners],
                normal,
                uv(j as f32 / corners as f32, length + spikes[j % corners].0),
                (other * cos - side * sin).normalize_or(other),
                1.0,
            );
        }
        // `strip` joins consecutive rings, so the splinters come right
        // after the last ring.
        debug_assert_eq!(jagged, last_ring + corners as u32 + 1);
        mesh.strip(last_ring, 2, corners as u32 + 1);
        // The break between them faces on along the limb: its own corners,
        // lit as the end grain.
        let cap = mesh.positions.len() as u32;
        for j in 0..=corners {
            let i = (jagged + j as u32) as usize;
            let (position, uv) = (Vec3::from(mesh.positions[i]), mesh.uvs[i]);
            mesh.push_weathered(position, direction, uv, side, 1.0);
        }
        let jagged = cap;
        let middle = mesh.positions.len() as u32;
        mesh.push_weathered(
            center + direction * radius * 0.1,
            direction,
            uv(0.5, length),
            direction.any_orthonormal_vector(),
            1.0,
        );
        for j in 0..corners as u32 {
            mesh.indices
                .extend_from_slice(&[jagged + j, jagged + j + 1, middle]);
        }
    }
}

/// Each ring's normals from the tube's own shape (round the ring, crossed
/// with along the tube), so the light always agrees with the faces, even
/// where a weld flares or a short limb's collar narrows fast. A corner
/// whose shape gives no direction keeps the one it has.
fn smooth_normals(rings: &mut [Ring], corners: usize) {
    let shaped: Vec<Vec<Vec3>> = (0..rings.len())
        .map(|r| {
            let (before, after) = (r.saturating_sub(1), (r + 1).min(rings.len() - 1));
            (0..=corners)
                .map(|j| {
                    let ring = &rings[r];
                    let round =
                        ring.points[(j + 1) % corners] - ring.points[(j + corners - 1) % corners];
                    let along = rings[after].points[j] - rings[before].points[j];
                    let normal = round.cross(along);
                    let given = ring.normals[j];
                    if normal.length_squared() < 1e-14 {
                        return given;
                    }
                    normal.normalize()
                })
                .collect()
        })
        .collect();
    for (ring, normals) in rings.iter_mut().zip(shaped) {
        ring.normals = normals;
    }
}

/// One ring of a tube: its corners (the first repeated last, for the
/// texture's seam), and how far along the limb each is.
#[derive(Clone, Default)]
struct Ring {
    points: Vec<Vec3>,
    normals: Vec<Vec3>,
    tangents: Vec<Vec3>,
    along: Vec<f32>,
}

/// How deep the hollows between buttresses sink into the trunk, as a
/// share of what a buttress stands out: so the light catches ridges rather
/// than a smooth bell (the coordinator's Oak review, 2026-12-29).
const FLUTE: f32 = 0.35;

/// The average of a buttress lobe's swell round the trunk,
/// `(0.5 + 0.5 cos a)^3` (5/16), less its hollows' (`FLUTE` of the rest).
const LOBE_AVERAGE: f32 = 5.0 / 16.0 - FLUTE * 11.0 / 16.0;

/// How high buttresses may run, in the trunk's radii (a quarter of them
/// left here, [`buttress_rise`]): higher than the round flare's
/// [`super::grow::FOOT_RADII`], as an oak's root ridges run a metre or
/// two up its trunk.
const BUTTRESS_RADII: f32 = 2.4;

/// How far the trunk's foot runs on under the ground, in units (a unit is
/// 0.35 m): 25 cm all round, and more under its outer edge for a slope of
/// [`FOOT_SLOPE`] (its tangent) down from where the tree stands, so its
/// foot never ends in a cut edge above the soil.
const FOOT_BURIED: f32 = 0.25 / 0.35;
const FOOT_SLOPE: f32 = 0.27;

/// How much the foot still widens all the way down under the ground: a
/// little, as a steep wall, not out into a shelf that a leaning tree or a
/// slope lifts out of the soil as a thin sheet.
const UNDER_SPREAD: f32 = 0.05;

/// How fast the foot's roots and buttresses go on out under the ground, as
/// a share of how fast they come out where they meet it: so they run on
/// into the soil, but steeply enough that a slope or a lean doesn't lift
/// them out of it as a shelf.
const UNDER_DIVE: f32 = 0.5;

/// The farthest out the foot's roots go under the ground for each unit
/// down, however steeply its flare meets the ground.
const UNDER_STEEPEST: f32 = 0.7;

/// The foot's roots: over how many of the trunk's radii above the ground
/// the trunk spreads out into them (an exponential, so the bark meets the
/// soil sloping out instead of standing on it as a wall with a cut edge,
/// the coordinator's Maple review, 2026-12-29), the most they reach out at
/// the ground as a share of the radius there, and how much of that is
/// round the whole foot rather than in the roots.
/// Low and uneven, each root reaching out its own way, so the foot isn't
/// a skirt (the next review).
const ROOT_BAND: f32 = 0.35;
const ROOT_REACH: f32 = 0.45;
const ROOT_ROUND: f32 = 0.1;

/// How the roots come down to the ground: their reach out from the trunk
/// falls off as `exp(-(h / band)^ROOT_SINK)` with height `h` over the root
/// band, so under 1 they meet the soil at a low slope and their tips sink
/// into it, where an exponential (1) brought them down at about 50 degrees
/// and their tips looked cut off (the Oak's foot review, 2026-12-31).
const ROOT_SINK: f32 = 0.7;

/// The average of a root's swell round the trunk, `(0.5 + 0.5 cos a)^3`,
/// times the roots' average reach (`0.4..1`).
const ROOT_AVERAGE: f32 = 5.0 / 16.0 * 0.7;

/// The trunk's base through the points `picks` (ending where the rest of
/// the trunk, `above`, begins): `detail.base_radial` times the trunk's
/// corners, swollen into root buttresses and cut by bark ridges that fade
/// out before its top, whose ring lies exactly on the trunk's first, so the
/// two meet without a gap.
fn base(trunk: &Tube<'_>, picks: &[usize], above: &[usize], detail: &Detail, mesh: &mut TreeMesh) {
    if picks.len() < 2 {
        return;
    }
    let recipe = trunk.recipe;
    let shape = &recipe.trunk;
    let stem = trunk.stem;
    let times = detail.base_radial.max(1) as usize;
    let corners = trunk.corners * times;
    let repeats = trunk.repeats_around();
    let sink = shape.sink.max(0.0);
    let top = stem.along[*picks.last().unwrap()] - sink;
    // Buttresses need corners to show; a coarse copy's base is round but
    // swollen by the lobes' average, so its foot is as big as the detailed
    // copy's and a forest's trees don't change foot as they change copy.
    let (buttress, round) = if times >= 2 {
        (shape.buttress.max(0.0), 0.0)
    } else {
        (0.0, shape.buttress.max(0.0) * LOBE_AVERAGE)
    };
    let relief = if detail.relief {
        shape.relief.max(0.0)
    } else {
        0.0
    };
    let lobes = shape.buttress_count.max(1) as f32;
    let buttress_height = shape
        .buttress_height
        .max(0.1)
        .min(shape.radius.max(0.05) * BUTTRESS_RADII);
    // The grain's spiral, as the rest of the trunk has it.
    let twist = recipe.bark.twist / 360.0;
    let ridges = shape.relief_ridges.max(1);
    // Where the lobes and ridges fall round the trunk, from the trunk's own
    // seed, so every copy agrees.
    let mut rng = Rng::new(recipe.seed, 0xBA5E);
    let lobe_phase = rng.range(0.0, std::f32::consts::TAU);
    let ridge_phases: [f32; 6] = std::array::from_fn(|_| rng.range(0.0, std::f32::consts::TAU));
    // A few roots, as many as the buttresses (between three and seven),
    // unevenly round the foot; a copy too coarse to show them gets their
    // average all round.
    // (a clump's foot is all under the soil: no roots to show)
    let reach = if top > 0.0 {
        (shape.root_spread.max(0.0) * 0.8).min(ROOT_REACH)
    } else {
        0.0
    };
    let root_band = shape.radius.max(0.05) * ROOT_BAND;
    let roots = shape.buttress_count.clamp(3, 7) as f32;
    let root_phases = [
        rng.range(0.0, std::f32::consts::TAU),
        rng.range(0.0, std::f32::consts::TAU),
    ];
    let root_reach: [f32; 7] = std::array::from_fn(|_| rng.range(0.4, 1.0));
    // How much the trunk's surface stands out at height `h` (at or above
    // the ground) and angle `a`, as a share of its radius: none at the top.
    let swell = |a: f32, h: f32| -> f32 {
        let fade = 1.0 - smoothstep(top * 0.55, top, h);
        // (rounder low down, so each ridge meets the soil as a rounded
        // root, not a sharp crest: the coordinator's Oak foot review)
        let round_low = 1.5 + 1.5 * smoothstep(0.0, buttress_height, h);
        let ridge = (0.5 + 0.5 * (lobes * (a - lobe_phase)).cos()).powf(round_low);
        let lobe = ridge - FLUTE * (1.0 - ridge);
        let rise = buttress_rise(h, buttress_height);
        let mut ridge = 0.0;
        for (octave, weight) in [(1u32, 0.6f32), (2, 0.3), (5, 0.1)] {
            let n = (ridges * octave) as f32;
            let i = octave as usize % 3;
            let wander = 0.4 * (h * 0.7 / octave as f32 + ridge_phases[i + 3]).sin();
            // `|sin(n a / 2)|` repeats every turn for any whole `n`: narrow
            // furrows between broad ridges, about 0 on average.
            ridge += weight * ((0.5 * n * a + ridge_phases[i] + wander).sin().abs() - 0.637);
        }
        // Its roots: all of their reach at the ground, a third of it a
        // root band up, and under the ground going on out (half as
        // fast as they meet it, so not into a shelf), so each runs on into
        // the soil instead of ending in an edge at the ground (the
        // coordinator's Oak foot review).
        let near = if h >= 0.0 {
            (-(h / root_band).powf(ROOT_SINK)).exp()
        } else {
            1.0 - UNDER_DIVE * h / root_band
        };
        let root = if times >= 2 {
            let wander = 0.6 * (2.0 * a + root_phases[1]).sin();
            let turn = roots * (a - root_phases[0]) + wander;
            // Which root this is, for its own reach (nearly nothing of
            // it is left where one root gives way to the next).
            let which = (turn / std::f32::consts::TAU).round().rem_euclid(roots) as usize;
            root_reach[which.min(6)] * (0.5 + 0.5 * turn.cos()).powi(3)
        } else {
            ROOT_AVERAGE
        };
        let spread = reach * near * (ROOT_ROUND + (1.0 - ROOT_ROUND) * root);
        fade * ((buttress * lobe + round) * rise + relief * ridge + spread)
    };
    let first = mesh.positions.len() as u32;
    let rings = picks.len();
    // Under the ground the foot keeps the shape it has at the ground,
    // widening only a little (the trunk's own skirt under there is for
    // its limbs' thickness, not to be drawn), but for its roots, which
    // run on down into the soil.
    // (the lowest ring at or above the ground, as it is: a clump's foot,
    // all under the soil, is drawn as it grew)
    let ground = picks
        .iter()
        .copied()
        .find(|&k| stem.along[k] >= sink)
        .unwrap_or(picks[picks.len() - 1]);
    let ground_radius = trunk.radius(ground);
    let mut grid = Vec::with_capacity(rings * (corners + 1));
    for &k in picks {
        let (_, side, other) = trunk.frame(k);
        let h = stem.along[k] - sink;
        let (radius, h, widen) = if h < 0.0 && sink > 0.0 && top > 0.0 {
            let under = (-h / sink).min(1.0);
            (ground_radius, h, 1.0 + UNDER_SPREAD * under)
        } else {
            (trunk.radius(k), h, 1.0)
        };
        for j in 0..=corners {
            let at = |j: usize| {
                let a = std::f32::consts::TAU * j as f32 / corners as f32;
                let out = side * a.cos() + other * a.sin();
                let swell = if h < 0.0 {
                    // (never farther out under the ground than down: a
                    // steep flare such as a Bald Cypress's would go on
                    // out into a shelf)
                    let ground = swell(a, 0.0);
                    ground + (swell(a, h) - ground).min(UNDER_STEEPEST * -h / radius.max(1e-3))
                } else {
                    swell(a, h)
                };
                stem.points[k] + out * radius * widen * (1.0 + swell)
            };
            let point = if k == *picks.last().unwrap() && j % times != 0 {
                // The top ring: between the trunk's own corners, on the
                // straight edge between them, where the trunk's ring is.
                let low = j - j % times;
                let f = (j % times) as f32 / times as f32;
                at(low).lerp(at(low + times), f)
            } else {
                at(j)
            };
            grid.push(point);
        }
    }
    let ring = corners + 1;
    // The lowest ring, straight down to under the foot's outer edge on a
    // slope (only a foot that stands above the ground: a clump's is all
    // under it).
    let on_ground = picks.iter().position(|&k| k == ground).unwrap_or(0);
    if top > 0.0 && on_ground > 0 {
        let centre = stem.points[ground];
        // (the widest of the rings at and under the ground: a leaning
        // foot's lower rings come up out of it on one side)
        let reach = grid[..(on_ground + 1) * ring]
            .iter()
            .map(|p| Vec2::new(p.x - centre.x, p.z - centre.z).length())
            .fold(0.0, f32::max);
        let floor = grid[..ring]
            .iter()
            .map(|p| p.y)
            .fold(f32::INFINITY, f32::min);
        let depth = (FOOT_BURIED + FOOT_SLOPE * reach).max(-floor);
        for point in &mut grid[..ring] {
            point.y = -depth;
        }
    }
    // The bark's picture laid evenly over the foot, rather than smeared
    // out over the flanks of its root ridges (far longer round than their
    // angle) and down its flare (longer than its height), the
    // coordinator's Oak foot review: round each ring by the distance along
    // it, as many times round as the trunk, and up each line of points by
    // the distance along the surface from the trunk.
    let around = |row: &[Vec3]| -> Vec<f32> {
        let mut run = vec![0.0; ring];
        for j in 1..ring {
            run[j] = run[j - 1] + row[j].distance(row[j - 1]);
        }
        run
    };
    let per_v = 1.0 / trunk.squeeze() / recipe.bark.uv_tile[1].max(0.01);
    let mut uvs = vec![[0.0f32; 2]; rings * ring];
    for r in (0..rings).rev() {
        let k = picks[r];
        let row = &grid[r * ring..][..ring];
        let run = around(row);
        for j in 0..ring {
            let share = if r == rings - 1 {
                // (exactly as the trunk's first ring, which it lies on)
                j as f32 / corners as f32
            } else {
                run[j] / run[corners].max(1e-4)
            };
            let v = if r == rings - 1 {
                trunk.v(k)
            } else {
                uvs[(r + 1) * ring + j][1] - row[j].distance(grid[(r + 1) * ring + j]) * per_v
            };
            uvs[r * ring + j] = [repeats * (share + twist * stem.along[k]), v];
        }
    }
    let seam_slope = trunk.slope(above, 0);
    let (top_direction, top_side, top_other) = trunk.frame(*picks.last().unwrap());
    for (r, &k) in picks.iter().enumerate() {
        let (_, side, other) = trunk.frame(k);
        for j in 0..=corners {
            let a = std::f32::consts::TAU * j as f32 / corners as f32;
            let point = grid[r * ring + j];
            let out = side * a.cos() + other * a.sin();
            let (normal, tangent) = if r == rings - 1 {
                // As the trunk's first ring has it, so the light doesn't
                // break at the join.
                let corner_out = |j: usize| {
                    let a = std::f32::consts::TAU * j as f32 / corners as f32;
                    top_side * a.cos() + top_other * a.sin()
                };
                let out = if j % times == 0 {
                    corner_out(j)
                } else {
                    let low = j - j % times;
                    let f = (j % times) as f32 / times as f32;
                    corner_out(low).lerp(corner_out(low + times), f)
                };
                let normal = (out + top_direction * seam_slope).normalize_or(out);
                let tangent = top_direction.cross(normal).normalize_or(top_side);
                (normal, tangent)
            } else {
                // From the neighbours on the grid: round the ring and along.
                let previous = grid[r * ring + (j + corners - 1) % corners];
                let next = grid[r * ring + (j + 1) % corners];
                let below = grid[r.saturating_sub(1) * ring + j];
                let higher = grid[(r + 1).min(rings - 1) * ring + j];
                let round = next - previous;
                let up = higher - below;
                let mut normal = round.cross(up).normalize_or(out);
                if normal.dot(out) < 0.0 {
                    normal = -normal;
                }
                let tangent = round.reject_from(normal).normalize_or(other);
                (normal, tangent)
            };
            mesh.push(point, normal, uvs[r * ring + j], tangent);
        }
    }
    mesh.strip(first, rings as u32, ring as u32);
}

/// How much of a buttress stands out `h` units up the trunk (under 0:
/// under the ground), where buttresses run `height` up it: all of it at the
/// ground and none twice as high, coming down like the bell of a trumpet,
/// steepest at the ground, and going on out under it ([`UNDER_DIVE`] as
/// fast). So a ridge
/// runs on into the soil rather than standing on it as an upright fin that
/// ends in a corner at the ground (the coordinator's Oak foot review,
/// 2026-12-29).
fn buttress_rise(h: f32, height: f32) -> f32 {
    let t = h / (2.0 * height.max(0.05));
    if t >= 0.0 {
        let left = (1.0 - t).max(0.0);
        left * left
    } else {
        1.0 - 2.0 * UNDER_DIVE * t
    }
}

fn smoothstep(low: f32, high: f32, x: f32) -> f32 {
    let t = ((x - low) / (high - low).max(1e-6)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// Moves the bark and base of `level` above where its recipe's upper bark
/// starts ([`super::Bark::upper`]) into `level.upper`: above a line `from`
/// of `height` up, raised and lowered round the tree by a smooth noise as
/// far as `ragged` says. Triangles the line crosses are cut along it, so
/// the two barks meet in a smooth, wandering edge rather than in steps a
/// triangle wide (the stair-stepped patches of Paul's 2026-12-29 birch).
pub(super) fn split_upper(recipe: &TreeRecipe, height: f32, level: &mut TreeLevel) {
    let Some(upper) = &recipe.bark.upper else {
        return;
    };
    let line = upper.from.clamp(0.0, 1.0) * height;
    let wander = upper.ragged.clamp(0.0, 1.0) * 0.15 * height;
    let blend = upper.blend.clamp(0.0, 0.5) * height;
    // The noise changes over about a trunk's width, so the line wanders
    // in tongues and flakes rather than a zigzag a triangle wide.
    let scale = (recipe.trunk.radius * 1.5).max(0.1);
    // How far above the line a point is (below 0: under it).
    let side = |point: Vec3| -> f32 {
        let noise = super::leaves::value_noise(point / scale, recipe.seed ^ 0xBA4C);
        // Tongues each reaching down its own way either side of the line
        // (slow up the trunk, quick round it), so the share of upper bark
        // grows gradually going up instead of in blocks.
        let flake = super::leaves::value_noise(
            point / (Vec3::new(0.12, 4.0, 0.12) * scale),
            recipe.seed ^ 0xF1A4,
        );
        point.y - (line + wander * (noise * 2.0 - 1.0) + blend * (flake * 2.0 - 1.0))
    };
    let mut upper = TreeMesh::default();
    for mesh in [&mut level.base, &mut level.bark] {
        let sides: Vec<f32> = mesh
            .positions
            .iter()
            .map(|&p| side(Vec3::from(p)))
            .collect();
        if sides.iter().all(|&s| s <= 0.0) {
            continue;
        }
        let (below, above) = mesh.cut(&sides);
        upper.append(&above);
        *mesh = below;
    }
    level.upper = upper;
}

/// A corner of a cut mesh: one of the old mesh's, or a point on its edge
/// from one corner to another, that far along it.
#[derive(Clone, Copy)]
enum Corner {
    Old(u32),
    Edge(u32, u32, f32),
}

/// One side of a cut ([`TreeMesh::cut`]): its mesh, and where each old
/// corner and edge point already went in it, so its triangles share them.
#[derive(Default)]
struct Half {
    mesh: TreeMesh,
    old: std::collections::HashMap<u32, u32>,
    edges: std::collections::HashMap<(u32, u32), u32>,
}

impl Half {
    fn triangle(&mut self, from: &TreeMesh, corners: [Corner; 3]) {
        for corner in corners {
            let index = self.corner(from, corner);
            self.mesh.indices.push(index);
        }
    }

    fn corner(&mut self, from: &TreeMesh, corner: Corner) -> u32 {
        let (a, b, t) = match corner {
            Corner::Old(a) => (a, a, 0.0),
            // The same point whichever way round the edge is named.
            Corner::Edge(a, b, t) if a > b => (b, a, 1.0 - t),
            Corner::Edge(a, b, t) => (a, b, t),
        };
        let known = if a == b {
            self.old.get(&a)
        } else {
            self.edges.get(&(a, b))
        };
        if let Some(&index) = known {
            return index;
        }
        let index = self.mesh.positions.len() as u32;
        let mesh = &mut self.mesh;
        let (i, j) = (a as usize, b as usize);
        let mix3 = |v: &[[f32; 3]]| Vec3::from(v[i]).lerp(Vec3::from(v[j]), t);
        let mix4 = |v: &[[f32; 4]]| Vec4::from(v[i]).lerp(Vec4::from(v[j]), t);
        let each = |len: usize| len == from.positions.len();
        mesh.positions.push(mix3(&from.positions).to_array());
        mesh.normals.push(
            mix3(&from.normals)
                .normalize_or(Vec3::from(from.normals[i]))
                .to_array(),
        );
        mesh.uvs.push(
            Vec2::from(from.uvs[i])
                .lerp(Vec2::from(from.uvs[j]), t)
                .to_array(),
        );
        if each(from.tangents.len()) {
            let tangent = mix4(&from.tangents);
            let along = tangent
                .truncate()
                .normalize_or(Vec3::from_slice(&from.tangents[i][..3]));
            mesh.tangents
                .push(along.extend(from.tangents[i][3]).to_array());
        }
        if each(from.crown.len()) {
            mesh.crown.push(mix4(&from.crown).to_array());
        }
        if each(from.weathering.len()) {
            let (w0, w1) = (from.weathering[i], from.weathering[j]);
            mesh.weathering.push(w0 + (w1 - w0) * t);
        }
        if each(from.colors.len()) {
            mesh.colors.push(mix4(&from.colors).to_array());
        }
        if each(from.limbs.len()) {
            mesh.limbs.push(if t < 0.5 {
                from.limbs[i]
            } else {
                from.limbs[j]
            });
        }
        if a == b {
            self.old.insert(a, index);
        } else {
            self.edges.insert((a, b), index);
        }
        index
    }
}
