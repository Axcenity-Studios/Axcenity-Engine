//! A palm's or a tree fern's crown of great leaves ([`Fronds`]) at the top
//! of its trunk, or a Joshua tree's rosette at the end of every arm:
//! feather fronds (leaflets in two rows along an arching midrib), fan
//! fronds (a stalk ending in a pleated fan) or stiff blades, each of real
//! triangles. The youngest stand up at the top, the oldest hang below, as
//! a palm sheds its leaves from the bottom of its crown.
//!
//! Every corner carries its packed colour (`paint.rs`): its sway grows out
//! along the frond from the trunk top's, and the outer leaflets flutter.

use glam::Vec3;

use super::mesher::TreeMesh;
use super::paint::Sway;
use super::recipe::{FrondKind, Fronds, TreeRecipe};
use super::skeleton::{Skeleton, variant_seed};
use crate::rng::Rng;

/// The golden angle: each frond turns this far round the trunk from the
/// one before, so the crown is even from every side.
const GOLDEN: f32 = 2.399_963;

/// The fronds of `recipe`'s tree number `variant`: a crown at the tip of
/// every limb of `skeleton` that bears no other (a palm's one trunk, a
/// Joshua tree's every arm), at `detail` (1 for the most detailed copy,
/// less for a simpler one: fewer leaflets or fan segments a frond, fewer
/// blades a rosette). `sway` gives each limb's sway weight. Empty when
/// the recipe has no fronds.
pub(super) fn mesh(
    recipe: &TreeRecipe,
    variant: u32,
    skeleton: &Skeleton,
    sway: &Sway,
    detail: f32,
) -> TreeMesh {
    let mut mesh = TreeMesh::default();
    let Some(fronds) = &recipe.fronds else {
        return mesh;
    };
    let stems = &skeleton.stems;
    let mut bears = vec![false; stems.len()];
    for stem in stems {
        if let Some((parent, _)) = stem.parent {
            bears[parent] = true;
        }
    }
    let detail = detail.clamp(0.0, 1.0);
    let seed = variant_seed(recipe.seed, variant);
    for (index, stem) in stems.iter().enumerate() {
        if bears[index] || stem.broken || stem.points.len() < 2 {
            continue;
        }
        let top = *stem.points.last().unwrap_or(&Vec3::ZERO);
        // A crown stands up, leant a little the way its limb grows.
        let axis = (stem.direction(stem.points.len() - 1) + Vec3::Y).normalize_or(Vec3::Y);
        let mut rng = Rng::new(seed, 0xF20D ^ ((index as u64) << 24));
        crown(
            &mut mesh,
            fronds,
            top,
            axis,
            sway.at(stems, index, 1.0),
            detail,
            &mut rng,
        );
    }
    mesh
}

/// One crown of `fronds` at `top`, standing along `axis`.
fn crown(
    mesh: &mut TreeMesh,
    fronds: &Fronds,
    top: Vec3,
    axis: Vec3,
    sway: f32,
    detail: f32,
    rng: &mut Rng,
) {
    let mut count = fronds.count.clamp(1, 96) as usize;
    if fronds.kind == FrondKind::Blades {
        // A rosette of many blades loses some on a simpler copy.
        count = ((count as f32 * detail).round() as usize).max(6.min(count));
    }
    let parts = ((fronds.leaflets.clamp(4, 200) as f32 * detail).round() as usize).max(4);
    let across = axis.any_orthonormal_vector();
    let across2 = axis.cross(across);
    let turn = rng.range(0.0, std::f32::consts::TAU);
    let droop = fronds.droop.clamp(0.0, 1.0);
    // Young fronds rise, old ones hang; fans and blades stand all round,
    // in a ball.
    let fall = match fronds.kind {
        FrondKind::Feather => 40.0 + 80.0 * droop,
        FrondKind::Fan => 70.0 + 60.0 * droop,
        FrondKind::Blades => 60.0 + 100.0 * droop,
    };
    for i in 0..count {
        // 0 the youngest, at the top, 1 the oldest.
        let age = if count > 1 {
            i as f32 / (count - 1) as f32
        } else {
            0.5
        };
        let azimuth = turn + i as f32 * GOLDEN + rng.range(-0.15, 0.15);
        let out = across * azimuth.cos() + across2 * azimuth.sin();
        let rise = (fronds.rise - age * fall + rng.range(-8.0, 8.0)).to_radians();
        let length =
            fronds.length.max(0.1) * (0.55 + 0.45 * (age * 1.8).min(1.0)) * rng.range(0.9, 1.1);
        let base = top - axis * length * 0.04 * age;
        let frond = Frond {
            base,
            heading: (out * rise.cos() + axis * rise.sin()).normalize_or(axis),
            length,
            arch: droop * (0.3 + 0.4 * age),
            sway,
            shade: rng.unit(),
            light: 1.0 - 0.35 * age,
        };
        match fronds.kind {
            FrondKind::Feather => feather(mesh, fronds, &frond, parts, rng),
            FrondKind::Fan => fan(mesh, fronds, &frond, parts),
            FrondKind::Blades => blade(mesh, fronds, &frond),
        }
    }
}

/// One frond's start, way, length and how much its tip arches down.
struct Frond {
    base: Vec3,
    heading: Vec3,
    length: f32,
    arch: f32,
    /// The sway weight of the limb it grows on, at its tip.
    sway: f32,
    /// Its own shade of the leaves' colour, 0 to 1.
    shade: f32,
    /// How much sky reaches it, 0 to 1 (the old, low ones are shaded).
    light: f32,
}

impl Frond {
    /// The midrib's point `t` (0 to 1) along it: out along its heading,
    /// arching down more toward its tip.
    fn at(&self, t: f32) -> Vec3 {
        self.base + self.heading * self.length * t - Vec3::Y * self.arch * self.length * t * t
    }

    /// Which way the midrib runs at `t`.
    fn tangent(&self, t: f32) -> Vec3 {
        (self.heading - Vec3::Y * self.arch * 2.0 * t).normalize_or(self.heading)
    }

    /// A corner's packed colour (`paint.rs`) at `t` along the frond,
    /// fluttering `flutter`.
    fn paint(&self, t: f32, flutter: f32) -> [f32; 4] {
        let sway = self.sway + (1.0 - self.sway) * 0.6 * t.clamp(0.0, 1.0);
        [
            (0.6 + 0.4 * self.light).clamp(0.0, 1.0),
            sway.clamp(0.0, 1.0),
            flutter.clamp(0.0, 1.0),
            self.shade,
        ]
    }
}

/// Adds a corner to `mesh`.
fn corner(mesh: &mut TreeMesh, position: Vec3, normal: Vec3, along: Vec3, color: [f32; 4]) {
    mesh.positions.push(position.to_array());
    mesh.normals.push(normal.to_array());
    mesh.uvs.push([0.5, 0.5]);
    mesh.tangents.push([along.x, along.y, along.z, 1.0]);
    mesh.colors.push(color);
}

/// The side of the midrib at `tangent`: level, as a frond's leaflets are.
fn side_of(tangent: Vec3) -> Vec3 {
    let side = tangent.cross(Vec3::Y);
    if side.length_squared() > 1e-6 {
        side.normalize()
    } else {
        tangent.any_orthonormal_vector()
    }
}

/// A feather frond: `parts` leaflets each side, longest in the middle,
/// hanging off the midrib in a shallow V.
fn feather(mesh: &mut TreeMesh, fronds: &Fronds, frond: &Frond, parts: usize, rng: &mut Rng) {
    let hang = 0.3 + 0.5 * fronds.droop.clamp(0.0, 1.0);
    for k in 0..parts {
        let t = 0.1 + 0.9 * (k as f32 + 0.5) / parts as f32;
        let p = frond.at(t);
        let tangent = frond.tangent(t);
        let side = side_of(tangent);
        let reach = fronds.width.max(0.01)
            * frond.length
            * (0.35 + 0.65 * (std::f32::consts::PI * t).sin())
            * rng.range(0.9, 1.1);
        // Leaflets narrower than the gap between them, so light shows
        // through a fern's lace.
        let wide = (reach * 0.11).min(frond.length * 0.9 / parts as f32 * 0.65);
        for s in [-1.0f32, 1.0] {
            let way = (side * s + tangent * 0.45 - Vec3::Y * hang).normalize_or(side * s);
            let mut normal = way.cross(tangent).normalize_or(Vec3::Y);
            if normal.y < 0.0 {
                normal = -normal;
            }
            let start = mesh.positions.len() as u32;
            let color = |at: f32| frond.paint(t, 0.15 + 0.35 * at);
            let b0 = p - tangent * wide * 0.5;
            let b1 = p + tangent * wide * 0.5;
            let m = p + way * reach * 0.55;
            corner(mesh, b0, normal, way, color(0.0));
            corner(mesh, b1, normal, way, color(0.0));
            corner(mesh, m - tangent * wide * 0.5, normal, way, color(0.5));
            corner(mesh, m + tangent * wide * 0.5, normal, way, color(0.5));
            corner(mesh, p + way * reach, normal, way, color(1.0));
            // Facing up (counter-clockwise seen from `normal`'s side): the
            // material is two-sided anyway.
            let quads = [[0, 1, 3], [0, 3, 2], [2, 3, 4]];
            let flip = tangent.cross(way).dot(normal) < 0.0;
            for [a, b, c] in quads {
                let tri = if flip { [a, c, b] } else { [a, b, c] };
                mesh.indices.extend(tri.map(|i| start + i));
            }
        }
    }
}

/// A fan frond: a thin stalk, then `parts` pleated segments spread round
/// its end, facing out, their tips hanging a little.
fn fan(mesh: &mut TreeMesh, fronds: &Fronds, frond: &Frond, parts: usize) {
    let stalk = 0.55;
    let middle = frond.at(stalk);
    let tangent = frond.tangent(stalk);
    let side = side_of(tangent);
    // The fan stands across the stalk's end, leant back to face out and
    // up: its rays spread round from the stalk's way.
    let up = side.cross(tangent).normalize_or(Vec3::Y);
    let up = if up.y < 0.0 { -up } else { up };
    let ahead = (tangent * 0.55 + up * 0.85).normalize_or(up);
    let face = ahead.cross(side).normalize_or(Vec3::Y);
    let face = if face.dot(tangent) < 0.0 { -face } else { face };
    // The stalk: a thin strip, edge-on from above.
    let thick = frond.length * 0.012;
    let start = mesh.positions.len() as u32;
    for (point, t) in [(frond.base, 0.0), (middle, stalk)] {
        corner(mesh, point - side * thick, up, tangent, frond.paint(t, 0.0));
        corner(mesh, point + side * thick, up, tangent, frond.paint(t, 0.0));
    }
    mesh.indices.extend([0, 1, 3, 0, 3, 2].map(|i| start + i));
    let radius = fronds.width.max(0.01) * frond.length;
    let spread = 1.9f32;
    let pleat = radius * 0.06;
    let droop = fronds.droop.clamp(0.0, 1.0);
    for k in 0..parts {
        let a0 = -spread + 2.0 * spread * k as f32 / parts as f32;
        let a1 = -spread + 2.0 * spread * (k + 1) as f32 / parts as f32;
        let mid = (a0 + a1) * 0.5;
        let ray = |a: f32| ahead * a.cos() + side * a.sin();
        // Each segment's tip hangs a little beyond the fan's edge.
        let tip =
            |a: f32, r: f32| middle + ray(a) * radius * r - Vec3::Y * droop * radius * 0.35 * r * r;
        // Whole out to half way, then split into a narrowing blade, every
        // other one folded up (the pleats).
        let fold = if k % 2 == 0 { face * pleat } else { Vec3::ZERO };
        let narrow = (a1 - a0) * 0.3;
        let start = mesh.positions.len() as u32;
        corner(mesh, middle, face, ray(mid), frond.paint(stalk, 0.1));
        corner(
            mesh,
            tip(a0, 0.5) + fold * 0.5,
            face,
            ray(mid),
            frond.paint(0.75, 0.25),
        );
        corner(
            mesh,
            tip(a1, 0.5) + fold * 0.5,
            face,
            ray(mid),
            frond.paint(0.75, 0.25),
        );
        corner(
            mesh,
            tip(a0 + narrow, 1.0) + fold,
            face,
            ray(mid),
            frond.paint(1.0, 0.45),
        );
        corner(
            mesh,
            tip(a1 - narrow, 1.0) + fold,
            face,
            ray(mid),
            frond.paint(1.0, 0.45),
        );
        corner(
            mesh,
            tip(mid, 1.35) + fold,
            face,
            ray(mid),
            frond.paint(1.0, 0.65),
        );
        for tri in [[0, 1, 2], [1, 3, 4], [1, 4, 2], [3, 5, 4]] {
            mesh.indices.extend(tri.map(|i| start + i));
        }
    }
}

/// A stiff, narrow blade (a yucca's leaf): wide at its foot, tapering
/// to a point, its sides folded up a little along its middle.
fn blade(mesh: &mut TreeMesh, fronds: &Fronds, frond: &Frond) {
    let wide = fronds.width.max(0.005) * frond.length;
    let t0 = frond.tangent(0.0);
    let side = side_of(t0);
    let up = side.cross(t0).normalize_or(Vec3::Y);
    let up = if up.y < 0.0 { -up } else { up };
    let start = mesh.positions.len() as u32;
    let fold = up * wide * 0.3;
    for (t, half) in [(0.0, 0.5), (0.5, 0.4)] {
        let p = frond.at(t);
        corner(
            mesh,
            p - side * wide * half,
            up,
            t0,
            frond.paint(t, 0.1 + 0.3 * t),
        );
        corner(
            mesh,
            p + fold * (1.0 - t),
            up,
            t0,
            frond.paint(t, 0.1 + 0.3 * t),
        );
        corner(
            mesh,
            p + side * wide * half,
            up,
            t0,
            frond.paint(t, 0.1 + 0.3 * t),
        );
    }
    corner(mesh, frond.at(1.0), up, t0, frond.paint(1.0, 0.6));
    for tri in [
        [0, 1, 4],
        [0, 4, 3],
        [1, 2, 5],
        [1, 5, 4],
        [3, 4, 6],
        [4, 5, 6],
    ] {
        mesh.indices.extend(tri.map(|i| start + i));
    }
}
