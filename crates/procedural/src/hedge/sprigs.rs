//! A hedge's sprigs: the tips of the shoots the clippers cut back, each a
//! small cut-out card of leaves (a cell of the look's atlas) rising out of
//! the shell and lying mostly along it, so the face reads as leaves over
//! leaves with shade between them. They point every way, so the clipped
//! face stays flat and only its outline is ragged; a hedge a season after
//! its clip has some long shoots standing out.

use glam::Vec3;

use super::shell::{Form, Solid};
use super::{HedgeMesh, HedgeRecipe};
use crate::rng::Rng;

/// A grown-out shoot's angle off the surface's normal, and how much longer
/// it is.
const SHOOT: (f32, f32, f32) = (0.25, 0.7, 1.6);
/// How far under the shell a sprig starts, as a share of its length:
/// lying along the face, any deeper and the shell hides it.
const SINK: f32 = 0.06;
/// The share of the atlas's cells that are its youngest, lightest sprig
/// (cell 0) on the top and the upper sides, and elsewhere.
const YOUNG_ON_TOP: f32 = 0.45;
const YOUNG: f32 = 0.04;
/// How far a sprig at the foot may reach into the ground, in units.
const GROUND_SINK: f32 = 0.08;

/// Places copy `level`'s sprigs on `form` between `span`'s ends:
/// `share` of the full copy's, each `grow` times as big.
pub(crate) fn place(
    form: &Form,
    recipe: &HedgeRecipe,
    span: (f32, f32, bool, bool),
    level: u64,
    share: f32,
    grow: f32,
) -> HedgeMesh {
    let mut mesh = HedgeMesh::default();
    let growth = recipe.growth.clamp(0.0, 1.0);
    let density = form.shape.density * share;
    if density <= 0.0 {
        return mesh;
    }
    let spacing = 1.0 / density.sqrt();
    let seed = u64::from(recipe.seed) ^ (level << 40);
    for face in form.faces(span) {
        // An end inside the next run at a corner: its sprigs would stand out
        // of that run's side.
        if form.at_corner(&face) {
            continue;
        }
        // A jittered grid over the face, from the face's own start, so a
        // piece's sprigs don't move when the hedge gets longer.
        let ia = (face.a.0 / spacing).floor() as i64;
        let ja = (face.a.1 / spacing).ceil() as i64;
        let ib = (face.b.0 / spacing).floor() as i64;
        let jb = (face.b.1 / spacing).ceil() as i64;
        for j in ib..jb {
            for i in ia..ja {
                let spot =
                    (face.index << 56) ^ ((i as u64 & 0xFF_FFFF) << 28) ^ (j as u64 & 0xFFF_FFFF);
                let mut rng = Rng::new(seed, spot);
                let a = (i as f32 + rng.unit()) * spacing;
                let b = (j as f32 + rng.unit()) * spacing;
                if a < face.a.0 || a >= face.a.1 || b < face.b.0 || b > face.b.1 {
                    continue;
                }
                // On a topiary shape a square of the box's face carries
                // more or less surface than its own: as many sprigs as
                // that surface needs.
                if form.solid != Solid::Block && rng.unit() > form.area_scale(&face, a, b) {
                    continue;
                }
                let (p, n) = form.point(&face, a, b);
                // Hollows stay bare, and so do small gaps between the
                // clumps, where the inside's dark pockets show.
                let q = face.origin + face.along * a + face.up * b;
                let on = form.rounded(q, face.out).0;
                if (form.hollow(on) > 0.5 || form.gap(on)) && rng.unit() < 0.9 {
                    continue;
                }
                // Fewer down at the foot, where a hedge is barest.
                let foot = (p.y / (0.18 * form.size.y).max(0.3)).clamp(0.0, 1.0);
                if rng.unit() > 0.35 + 0.65 * foot {
                    continue;
                }
                sprig(&mut mesh, form, p, n, &mut rng, growth, grow, face.out);
            }
        }
    }
    mesh
}

#[allow(clippy::too_many_arguments)]
fn sprig(
    mesh: &mut HedgeMesh,
    form: &Form,
    p: Vec3,
    n: Vec3,
    rng: &mut Rng,
    growth: f32,
    grow: f32,
    out: Vec3,
) {
    let shoot = rng.unit() < 0.12 * growth;
    let mut length = form.shape.sprig * grow * rng.range(0.8, 1.25);
    let lie = if shoot {
        length *= SHOOT.2;
        rng.range(SHOOT.0, SHOOT.1)
    } else {
        rng.range(form.shape.lie.0, form.shape.lie.1)
    };
    // Which way along the surface it points: any way (all one way reads
    // as combed fur).
    let helper = if n.y.abs() > 0.9 { Vec3::X } else { Vec3::Y };
    let t1 = helper.cross(n).normalize();
    let t2 = n.cross(t1);
    let turn = rng.range(0.0, std::f32::consts::TAU);
    let t = t1 * turn.cos() + t2 * turn.sin();
    let up = (n * lie.cos() + t * lie.sin()).normalize();
    let side = up.cross(n).normalize_or(t1);
    // Twisted a little about its own length, so it doesn't lie flat.
    let side = (side + n * rng.range(-0.35, 0.35)).normalize();
    let width = length * 0.95;
    let base = p - n * length * SINK;
    let mut facing = side.cross(up).normalize_or(n);
    if facing.dot(n) < 0.0 {
        facing = -facing;
    }
    let normal = (n * 0.7 + facing * 0.3).normalize();
    let upper = p.y > form.size.y * 0.7 || out.y > 0.5;
    let young = rng.unit() < if upper { YOUNG_ON_TOP } else { YOUNG };
    let cell = if young { 0 } else { 1 + rng.below(3) };
    let (cu, cv) = ((cell % 2) as f32 * 0.5, (cell / 2) as f32 * 0.5);
    // The sides a little darker than the top, which sees the whole sky.
    let open = form.openness(p.y) * (0.72 + 0.28 * n.y.max(0.0));
    let shade = rng.unit();
    let foot = [open * 0.75, 0.0, 0.0, shade];
    let tip = [open, 0.02, 0.5, shade];
    let mut corners = [
        (base - side * width / 2.0, [cu, cv + 0.5], foot),
        (base + side * width / 2.0, [cu + 0.5, cv + 0.5], foot),
        (base + side * width / 2.0 + up * length, [cu + 0.5, cv], tip),
        (base - side * width / 2.0 + up * length, [cu, cv], tip),
    ];
    // None reaches more than a little into the ground.
    let lowest = corners.iter().map(|c| c.0.y).fold(f32::MAX, f32::min);
    if lowest < -GROUND_SINK {
        for corner in &mut corners {
            corner.0.y += -GROUND_SINK - lowest;
        }
    }
    let first = mesh.positions.len() as u32;
    for (position, uv, color) in corners {
        mesh.push(position, normal, uv, color);
    }
    let q = [first, first + 1, first + 2, first + 3];
    let p0 = corners[0].0;
    let facing_out = (corners[1].0 - p0).cross(corners[3].0 - p0).dot(normal) >= 0.0;
    if facing_out {
        mesh.indices.extend([q[0], q[1], q[2], q[0], q[2], q[3]]);
    } else {
        mesh.indices.extend([q[0], q[2], q[1], q[0], q[3], q[2]]);
    }
}
