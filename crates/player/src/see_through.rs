//! What a player sees through a garment, drawn as the game draws it: the
//! skin, or a lower layer, in front of the garment's outside where it
//! comes through it. The fit gate's other checks measure corners (a body
//! corner more than `POKE` outside the cloth that covers it at rest); this
//! one draws the body and its garments with a depth buffer from round the
//! character, as the game does (only the triangles drawn: the skin the
//! worn items hide is left out), so a corner no check follows, or the
//! skin between corners, is caught where it shows.
//!
//! Each mesh is drawn on its own into two depth layers per view: its
//! nearest triangle facing the viewer (its outside) and its nearest facing
//! away (its inside). A pixel shows `under` through `garment` when the
//! garment's outside is what it would show there, `under` is nearer by
//! more than [`EPS`] and less than [`DEEP`], its far side lies behind the
//! garment's outside (it comes through it, rather than lying in front of
//! it, as an arm in front of a shirt does), nothing else is nearer, and
//! the garment shows all round it (else it is skin beside an opening,
//! such as the neck above a collar).
//! The views look at the character from 8 sides level and from 4 sides
//! above, orthographically, at [`PIXEL`] a pixel.

use axcenity_render::glam::Vec3;

use crate::fit_gate_tests::Posed;

/// A pixel's size (metres).
pub(crate) const PIXEL: f32 = 0.004;
/// How far in front of a garment's outside something must be to count
/// as through it (metres): nearer is the depth buffer's own noise.
pub(crate) const EPS: f32 = 0.001;
/// How far in front at most: farther is beside the garment or in front of
/// it, not through it.
pub(crate) const DEEP: f32 = 0.014;

/// How far (pixels) each way the garment must show round a pixel of
/// skin for it to count as through the garment rather than beside it.
const ROUND: i64 = 6;
/// The 8 ways looked along for it.
const WAYS: [(i64, i64); 8] = [
    (1, 0),
    (1, 1),
    (0, 1),
    (-1, 1),
    (-1, 0),
    (-1, -1),
    (0, -1),
    (1, -1),
];

/// One view: its way (unit, toward the character) and the axes across it.
struct View {
    way: Vec3,
    right: Vec3,
    up: Vec3,
}

fn views() -> Vec<View> {
    let mut out = Vec::new();
    for (count, down) in [(8, 0.0f32), (4, 35.0f32.to_radians())] {
        for k in 0..count {
            let turn = k as f32 * std::f32::consts::TAU / count as f32;
            let level = Vec3::new(turn.sin(), 0.0, turn.cos());
            let way = (level * down.cos() - Vec3::Y * down.sin()).normalize();
            let right = way.cross(Vec3::Y).normalize();
            let up = right.cross(way);
            out.push(View { way, right, up });
        }
    }
    out
}

/// A mesh's two depth layers in one view: its outside's nearest depth
/// and its inside's, per pixel (`INFINITY` where it isn't drawn).
struct Layers {
    outside: Vec<f32>,
    inside: Vec<f32>,
}

/// Draws `mesh` into `width` × `height` pixels of `view`, the picture's
/// corner at `origin` (across, up).
fn draw(mesh: &Posed, view: &View, origin: (f32, f32), width: usize, height: usize) -> Layers {
    let mut layers = Layers {
        outside: vec![f32::INFINITY; width * height],
        inside: vec![f32::INFINITY; width * height],
    };
    let project = |p: Vec3| {
        (
            (p.dot(view.right) - origin.0) / PIXEL,
            (p.dot(view.up) - origin.1) / PIXEL,
            p.dot(view.way),
        )
    };
    let placed: Vec<(f32, f32, f32)> = mesh.positions.iter().map(|&p| project(p)).collect();
    for triangle in &mesh.triangles {
        let [a, b, c] = triangle.map(|k| mesh.positions[k as usize]);
        let facing = (b - a).cross(c - a).dot(view.way) < 0.0;
        let [pa, pb, pc] = triangle.map(|k| placed[k as usize]);
        let area = (pb.0 - pa.0) * (pc.1 - pa.1) - (pc.0 - pa.0) * (pb.1 - pa.1);
        if area.abs() < 1e-9 {
            continue;
        }
        let (left, right) = (pa.0.min(pb.0).min(pc.0), pa.0.max(pb.0).max(pc.0));
        let (low, high) = (pa.1.min(pb.1).min(pc.1), pa.1.max(pb.1).max(pc.1));
        if right < 0.0 || high < 0.0 || left > width as f32 || low > height as f32 {
            continue;
        }
        let x0 = left.floor().max(0.0) as usize;
        let x1 = (right.ceil() as usize).min(width.saturating_sub(1));
        let y0 = low.floor().max(0.0) as usize;
        let y1 = (high.ceil() as usize).min(height.saturating_sub(1));
        let layer = if facing {
            &mut layers.outside
        } else {
            &mut layers.inside
        };
        for y in y0..=y1 {
            for x in x0..=x1 {
                let (px, py) = (x as f32 + 0.5, y as f32 + 0.5);
                let wa = ((pb.0 - px) * (pc.1 - py) - (pc.0 - px) * (pb.1 - py)) / area;
                let wb = ((pc.0 - px) * (pa.1 - py) - (pa.0 - px) * (pc.1 - py)) / area;
                let wc = 1.0 - wa - wb;
                if wa < 0.0 || wb < 0.0 || wc < 0.0 {
                    continue;
                }
                let depth = wa * pa.2 + wb * pb.2 + wc * pc.2;
                let at = &mut layer[y * width + x];
                if depth < *at {
                    *at = depth;
                }
            }
        }
    }
    layers
}

/// For each pair (`under`, `garment`) of indices into `meshes`: how many
/// pixels, over every view, show `under` through `garment`, and the side
/// of a square of that much (metres: 4 pixels are 8 mm), the size the
/// gate's records keep.
pub(crate) fn seen_through(meshes: &[&Posed], pairs: &[(usize, usize)]) -> Vec<(usize, f32)> {
    let mut out = vec![(0, 0.0f32); pairs.len()];
    if pairs.is_empty() {
        return out;
    }
    for view in views() {
        // Only round the garments checked: nothing else can count.
        let (mut lo, mut hi) = (Vec3::splat(f32::INFINITY), Vec3::splat(f32::NEG_INFINITY));
        let mut checked: Vec<usize> = pairs.iter().map(|&(_, garment)| garment).collect();
        checked.sort_unstable();
        checked.dedup();
        for mesh in checked.iter().map(|&k| meshes[k]) {
            for &p in &mesh.positions {
                let q = Vec3::new(p.dot(view.right), p.dot(view.up), 0.0);
                lo = lo.min(q);
                hi = hi.max(q);
            }
        }
        if !lo.is_finite() {
            continue;
        }
        let margin = Vec3::splat((ROUND + 1) as f32 * PIXEL);
        // The pixels sit on a grid fixed in the world, so a reading
        // doesn't move with what else is worn.
        let lo = ((lo - margin) / PIXEL).floor() * PIXEL;
        let hi = hi + margin;
        let width = ((hi.x - lo.x) / PIXEL).ceil() as usize + 1;
        let height = ((hi.y - lo.y) / PIXEL).ceil() as usize + 1;
        let drawn: Vec<Layers> = meshes
            .iter()
            .map(|mesh| draw(mesh, &view, (lo.x, lo.y), width, height))
            .collect();
        // Which mesh each pixel shows (`usize::MAX`: none).
        let shows: Vec<usize> = (0..width * height)
            .map(|pixel| {
                drawn
                    .iter()
                    .enumerate()
                    .map(|(k, l)| (k, l.outside[pixel].min(l.inside[pixel])))
                    .filter(|(_, depth)| depth.is_finite())
                    .min_by(|a, b| a.1.total_cmp(&b.1))
                    .map_or(usize::MAX, |(k, _)| k)
            })
            .collect();
        // The garment shows all round the pixel, within `ROUND` pixels
        // each of 8 ways: else it is skin beside an opening of it (the
        // neck above a collar, a wrist past a cuff), not through it.
        let round = |pixel: usize, garment: usize| {
            let (x, y) = ((pixel % width) as i64, (pixel / width) as i64);
            WAYS.iter().all(|&(dx, dy)| {
                (1..=ROUND).any(|step| {
                    let (px, py) = (x + dx * step, y + dy * step);
                    (0..width as i64).contains(&px)
                        && (0..height as i64).contains(&py)
                        && shows[(py * width as i64 + px) as usize] == garment
                })
            })
        };
        for (pixel, &first) in shows.iter().enumerate() {
            if first == usize::MAX {
                continue;
            }
            for (slot, &(under, garment)) in pairs.iter().enumerate() {
                if first != under {
                    continue;
                }
                let (g, u) = (&drawn[garment], &drawn[under]);
                let front = g.outside[pixel];
                if !front.is_finite() || g.inside[pixel] < front {
                    continue;
                }
                let near = u.outside[pixel].min(u.inside[pixel]);
                let far = u.outside[pixel].max(u.inside[pixel]);
                let ahead = front - near;
                if ahead > EPS && ahead < DEEP && far > front && round(pixel, garment) {
                    out[slot].0 += 1;
                }
            }
        }
    }
    for (pixels, side) in &mut out {
        *side = (*pixels as f32).sqrt() * PIXEL;
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn quad(name: &str, z: f32, half: f32, out: f32) -> Posed {
        // A square facing +z (`out` 1) or -z (-1), at depth `z`.
        let positions = vec![
            Vec3::new(-half, -half, z),
            Vec3::new(half, -half, z),
            Vec3::new(half, half, z),
            Vec3::new(-half, half, z),
        ];
        let triangles = if out > 0.0 {
            vec![[0, 1, 2], [0, 2, 3]]
        } else {
            vec![[0, 2, 1], [0, 3, 2]]
        };
        Posed {
            name: name.to_owned(),
            normals: vec![Vec3::Z * out; 4],
            positions,
            triangles,
        }
    }

    /// A box, closed, centred at `at`, `half` wide each way.
    fn cube(name: &str, at: Vec3, half: f32) -> Posed {
        let mut positions = Vec::new();
        for k in 0..8 {
            let s = |bit: usize| if k & bit != 0 { half } else { -half };
            positions.push(at + Vec3::new(s(1), s(2), s(4)));
        }
        let faces = [
            [0, 2, 3, 1],
            [4, 5, 7, 6],
            [0, 1, 5, 4],
            [2, 6, 7, 3],
            [0, 4, 6, 2],
            [1, 3, 7, 5],
        ];
        let triangles = faces
            .iter()
            .flat_map(|f| [[f[0], f[1], f[2]], [f[0], f[2], f[3]]])
            .collect();
        Posed {
            name: name.to_owned(),
            normals: vec![Vec3::Y; 8],
            positions,
            triangles,
        }
    }

    /// Skin swelling 5 mm through cloth shows from outside; skin 5 mm
    /// under it, or in front of it by a hand's width, doesn't.
    #[test]
    fn skin_through_cloth_shows_and_under_it_doesnt() {
        // A shirt's front, its outside facing +z at z 0.1.
        let shirt = quad("Shirt", 0.1, 0.1, 1.0);
        let through = cube("Body", Vec3::new(0.0, 0.0, 0.1), 0.005);
        let under = cube("Body", Vec3::new(0.0, 0.0, 0.09), 0.005);
        let ahead = cube("Body", Vec3::new(0.0, 0.0, 0.2), 0.005);
        let count = |body: &Posed| seen_through(&[body, &shirt], &[(0, 1)])[0].0;
        assert!(count(&through) > 0, "through");
        assert_eq!(count(&under), 0, "under");
        assert_eq!(count(&ahead), 0, "in front");
        // Skin past the shirt's edge, as a neck above a collar, is beside
        // it, not through it.
        let beside = cube("Body", Vec3::new(0.1, 0.0, 0.1), 0.01);
        assert_eq!(count(&beside), 0, "beside the edge");
    }
}
