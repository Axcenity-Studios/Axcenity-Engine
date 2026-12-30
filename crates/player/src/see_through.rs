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
/// The most corners round a hole in a garment's mesh: a closed loop of
/// open edges this short is a hole (an unjoined slit, a button's hole),
/// a longer one an opening (a neck, a cuff, a keyhole neckline).
const HOLE_CORNERS: usize = 8;
/// How far across a hole must be to count (metres): a button's or a
/// buckle's hole is shorter, and is the garment's own.
pub(crate) const HOLE_ACROSS: f32 = 0.012;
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

/// The small holes in a mesh, each as the places round it: the closed
/// loops of at most [`HOLE_CORNERS`] open edges (edges of one triangle
/// only), its corners welded by place.
pub(crate) fn hole_rings(mesh: &Posed) -> Vec<Vec<Vec3>> {
    use std::collections::HashMap;
    let key = |p: Vec3| (p * 1.0e5).round().to_array().map(|v| v as i64);
    let mut place: HashMap<[i64; 3], u32> = HashMap::new();
    let mut at = Vec::new();
    let welded: Vec<u32> = mesh
        .positions
        .iter()
        .map(|&p| {
            *place.entry(key(p)).or_insert_with(|| {
                at.push(p);
                at.len() as u32 - 1
            })
        })
        .collect();
    let mut edges: HashMap<(u32, u32), u32> = HashMap::new();
    for triangle in &mesh.triangles {
        let [a, b, c] = triangle.map(|k| welded[k as usize]);
        for (u, v) in [(a, b), (b, c), (c, a)] {
            *edges.entry((u.min(v), u.max(v))).or_default() += 1;
        }
    }
    let mut beside: HashMap<u32, Vec<u32>> = HashMap::new();
    for (&(u, v), &n) in &edges {
        if n == 1 {
            beside.entry(u).or_default().push(v);
            beside.entry(v).or_default().push(u);
        }
    }
    let mut rings = Vec::new();
    let mut seen = std::collections::HashSet::new();
    let mut starts: Vec<u32> = beside.keys().copied().collect();
    starts.sort_unstable();
    for start in starts {
        if seen.contains(&start) || beside[&start].len() != 2 {
            continue;
        }
        // Walk round the loop by its neighbours.
        let (mut ring, mut before, mut now) = (vec![start], start, beside[&start][0]);
        seen.insert(start);
        let closed = loop {
            if now == start {
                break true;
            }
            let next = &beside[&now];
            if next.len() != 2 || !seen.insert(now) {
                break false;
            }
            ring.push(now);
            let ahead = if next[0] == before { next[1] } else { next[0] };
            (before, now) = (now, ahead);
        };
        if !closed || ring.len() > HOLE_CORNERS {
            continue;
        }
        rings.push(ring.iter().map(|&k| at[k as usize]).collect());
    }
    rings
}

/// The longest distance between two corners of a ring (metres).
pub(crate) fn across(ring: &[Vec3]) -> f32 {
    ring.iter()
        .flat_map(|a| ring.iter().map(move |b| a.distance(*b)))
        .fold(0.0, f32::max)
}

/// A mesh's small holes ([`hole_rings`]) at least [`HOLE_ACROSS`] across,
/// each as a fan of triangles across it.
fn holes(mesh: &Posed) -> Posed {
    let mut fans = Posed {
        name: mesh.name.clone(),
        positions: Vec::new(),
        normals: Vec::new(),
        triangles: Vec::new(),
    };
    for ring in hole_rings(mesh)
        .into_iter()
        .filter(|ring| across(ring) >= HOLE_ACROSS)
    {
        let first = fans.positions.len() as u32;
        fans.normals.extend(ring.iter().map(|_| Vec3::Z));
        fans.positions.extend(ring);
        for k in 1..fans.positions.len() as u32 - first - 1 {
            fans.triangles.push([first, first + k, first + k + 1]);
        }
    }
    fans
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
    // Each checked garment's small holes (the rest stay empty).
    let mut gaps: Vec<Option<Posed>> = vec![None; meshes.len()];
    for &(_, garment) in pairs {
        if gaps[garment].is_none() {
            gaps[garment] = Some(holes(meshes[garment]));
        }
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
        // Where each checked garment's small holes lie in the picture.
        let in_hole: Vec<Vec<bool>> = gaps
            .iter()
            .map(|gap| match gap {
                Some(fans) if !fans.triangles.is_empty() => {
                    let l = draw(fans, &view, (lo.x, lo.y), width, height);
                    (0..width * height)
                        .map(|k| l.outside[k].min(l.inside[k]).is_finite())
                        .collect()
                }
                _ => Vec::new(),
            })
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
        // neck above a collar, a wrist past a cuff), not through it. Gives
        // the garment's depth at the pixel, read from where it shows round
        // it.
        let round = |pixel: usize, garment: usize| {
            let (x, y) = ((pixel % width) as i64, (pixel / width) as i64);
            let mut hits = [(0.0f32, 0.0f32); 8];
            for (hit, &(dx, dy)) in hits.iter_mut().zip(&WAYS) {
                *hit = (1..=ROUND).find_map(|step| {
                    let (px, py) = (x + dx * step, y + dy * step);
                    if !(0..width as i64).contains(&px) || !(0..height as i64).contains(&py) {
                        return None;
                    }
                    let at = (py * width as i64 + px) as usize;
                    (shows[at] == garment).then(|| {
                        let l = &drawn[garment];
                        (step as f32, l.outside[at].min(l.inside[at]))
                    })
                })?;
            }
            // Its depth here, read across each pair of opposite ways
            // (`WAYS` lists a way 4 after its opposite) by how far each
            // hit is, so a slanted garment reads as it lies.
            let level = (0..4)
                .map(|k| {
                    let ((s1, z1), (s2, z2)) = (hits[k], hits[k + 4]);
                    (z1 * s2 + z2 * s1) / (s1 + s2)
                })
                .sum::<f32>()
                / 4.0;
            Some(level)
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
                let Some(level) = round(pixel, garment) else {
                    continue;
                };
                let front = g.outside[pixel];
                let near = u.outside[pixel].min(u.inside[pixel]);
                let far = u.outside[pixel].max(u.inside[pixel]);
                // Through a hole in the garment's mesh: none of it in front
                // here, and what shows deeper than the garment round it.
                // (Skin seen into an opening, a cuff end on, is left out:
                // only a small hole counts.)
                let hole = in_hole[garment].get(pixel) == Some(&true)
                    && front.min(g.inside[pixel]) >= near
                    && near > level + EPS;
                let through = front.is_finite() && g.inside[pixel] >= front && {
                    let ahead = front - near;
                    ahead > EPS && ahead < DEEP && far > front
                };
                if hole || through {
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

    /// Skin under a hole in the cloth shows, though no cloth is in front
    /// of it.
    #[test]
    fn skin_through_a_hole_in_the_cloth_shows() {
        // A shirt's front with a 2 cm square hole in its middle.
        let (z, half, gap) = (0.1, 0.1, 0.01);
        let rows = [-half, -gap, gap, half];
        let mut positions = Vec::new();
        for &y in &rows {
            for &x in &rows {
                positions.push(Vec3::new(x, y, z));
            }
        }
        let mut triangles = Vec::new();
        for j in 0..3u32 {
            for i in 0..3u32 {
                if (i, j) == (1, 1) {
                    continue;
                }
                let k = j * 4 + i;
                triangles.push([k, k + 1, k + 5]);
                triangles.push([k, k + 5, k + 4]);
            }
        }
        let shirt = Posed {
            name: "Shirt".to_owned(),
            normals: vec![Vec3::Z; positions.len()],
            positions,
            triangles,
        };
        let count = |body: &Posed| seen_through(&[body, &shirt], &[(0, 1)])[0].0;
        let skin = quad("Body", 0.093, 0.09, 1.0);
        assert!(count(&skin) > 0, "skin under the hole");
        let whole = quad("Shirt", z, half, 1.0);
        let unholed = seen_through(&[&skin, &whole], &[(0, 1)])[0].0;
        assert_eq!(unholed, 0, "the same skin under a whole shirt");
    }
}
