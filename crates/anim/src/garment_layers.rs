//! Clothing worn over clothing (2026-12-29): a simulated garment's cloth is
//! kept outside the simulated garments worn under it on the same body, as
//! it is kept off the skin. Each garment's cloth moves on its own
//! ([`crate::garment_cloth`]), and nothing kept one out of another: as a
//! character walked, the jeans came through the back hem of 12 of the 20
//! tops in the human wardrobe (Paul, 2026-12-29, the grey T-shirt), and the
//! suit trousers through the suit jacket.
//!
//! Which garment is worn over which is the item's wearing order
//! (`avatar`'s `ItemManifest::wearing_order`: its layer, then its slot),
//! which the character applier writes on each garment as the
//! [`WEARING_ORDER`] attribute: a top over a bottom, a bottom over a
//! tucked-in top. The first update a garment has garments under it, each
//! of its corners within [`REACH`] of one of their triangles (and not more
//! than [`INSIDE`] inside it) is bound to the nearest point of that
//! triangle. Each update after its cloth step, a bound corner lying less
//! than [`GAP`] outside that place of the cloth under it, as that cloth is
//! now, is moved out along the triangle's normal until it lies that far
//! out. The garments under it are stepped first.

use std::collections::HashMap;
use std::sync::Arc;

use glam::Vec3;

/// The attribute on a worn garment that says how far out it is worn: a
/// garment is kept outside the ones on the same body with a lower one.
pub const WEARING_ORDER: &str = "WearingOrder";

/// How near a corner of a garment must lie to the cloth of one worn under
/// it, when it is bound, to be kept outside it (on a body 1.75 tall).
const REACH: f32 = 0.03;
/// How far inside that cloth a corner may already lie, when it is bound,
/// and still be bound (and pushed out): some tops' files sit 1 to 3 cm
/// inside the jeans at the hips (a T-shirt's hem), and bound only to 1 cm
/// a third of the T-shirt's corners inside them stayed there.
const INSIDE: f32 = 0.03;
/// How far outside the cloth under it a bound corner is kept.
const GAP: f32 = 0.002;
/// A bound corner this far across its triangle's plane from the place it
/// is bound to has slid off it, and isn't pushed.
const SLID: f32 = 0.06;

/// A garment's cloth as it is this update, for the garments worn over it.
pub(crate) struct Under {
    /// Which garment it is (its Instance's bits).
    pub(crate) key: u64,
    /// Its particles, in the world.
    pub(crate) points: Vec<Vec3>,
    /// Its triangles, facing out, by particle.
    pub(crate) triangles: Arc<[[u32; 3]]>,
}

/// A garment's corners bound to the cloth of the garments under it.
pub(crate) struct Over {
    /// The garments under it it was bound to, with their particle counts.
    under: Vec<(u64, usize)>,
    binds: Vec<Bind>,
}

struct Bind {
    particle: u32,
    under: u16,
    triangle: [u32; 3],
    bary: Vec3,
}

/// The nearest place on the cloth of the garments under a corner.
#[derive(Clone, Copy)]
struct Near {
    /// Which of the garments under it.
    under: u16,
    triangle: [u32; 3],
    /// The place's barycentric weights on `triangle`.
    bary: Vec3,
    /// How far out along the triangle's normal the corner lies.
    out: f32,
}

/// The nearest place on the cloth of `unders` to each of `points`, within
/// `reach`.
fn nearest(points: &[Vec3], unders: &[&Under], reach: f32) -> Vec<Option<Near>> {
    // Corners within `reach` of a point lie in its cell or one beside it.
    let cell = |p: Vec3| (p / reach).floor().as_ivec3().to_array();
    let mut best: Vec<(f32, Option<Near>)> = vec![(reach, None); points.len()];
    for (u, under) in unders.iter().enumerate() {
        let mut touching: Vec<Vec<u32>> = vec![Vec::new(); under.points.len()];
        for (t, triangle) in under.triangles.iter().enumerate() {
            for &corner in triangle {
                if let Some(list) = touching.get_mut(corner as usize) {
                    list.push(t as u32);
                }
            }
        }
        let mut cells: HashMap<[i32; 3], Vec<u32>> = HashMap::new();
        for (i, &p) in under.points.iter().enumerate() {
            cells.entry(cell(p)).or_default().push(i as u32);
        }
        let mut seen = Vec::new();
        for (particle, &p) in points.iter().enumerate() {
            let [x, y, z] = cell(p);
            seen.clear();
            for dx in -1..=1 {
                for dy in -1..=1 {
                    for dz in -1..=1 {
                        for &corner in cells.get(&[x + dx, y + dy, z + dz]).into_iter().flatten() {
                            seen.extend_from_slice(&touching[corner as usize]);
                        }
                    }
                }
            }
            seen.sort_unstable();
            seen.dedup();
            for &t in &seen {
                let triangle = under.triangles[t as usize];
                let [a, b, c] = triangle.map(|k| under.points[k as usize]);
                let Some(normal) = (b - a).cross(c - a).try_normalize() else {
                    continue;
                };
                let bary = crate::garment_cloth::closest_on_triangle(p, a, b, c);
                let on = a * bary.x + b * bary.y + c * bary.z;
                let distance = on.distance(p);
                if distance < best[particle].0 {
                    best[particle] = (
                        distance,
                        Some(Near {
                            under: u as u16,
                            triangle,
                            bary,
                            out: (p - on).dot(normal),
                        }),
                    );
                }
            }
        }
    }
    best.into_iter().map(|(_, near)| near).collect()
}

/// How far inside the cloth of `unders` each of `points` lies, for those
/// within `reach` of it (0 for the rest and those outside it).
#[cfg(test)]
pub(crate) fn inside(points: &[Vec3], unders: &[&Under], reach: f32) -> Vec<f32> {
    nearest(points, unders, reach)
        .into_iter()
        .map(|near| near.map_or(0.0, |near| (-near.out).max(0.0)))
        .collect()
}

impl Over {
    /// Binds the particles at `points` (a garment's, in the world) to the
    /// nearest place on the cloth of `unders`; `scale` is how many times
    /// 1.75 tall its body is.
    pub(crate) fn new(points: &[Vec3], unders: &[&Under], scale: f32) -> Self {
        let binds = nearest(points, unders, REACH * scale)
            .into_iter()
            .enumerate()
            .filter_map(|(particle, near)| {
                let near = near?;
                (near.out > -INSIDE * scale).then_some(Bind {
                    particle: particle as u32,
                    under: near.under,
                    triangle: near.triangle,
                    bary: near.bary,
                })
            })
            .collect();
        Self {
            under: unders.iter().map(|u| (u.key, u.points.len())).collect(),
            binds,
        }
    }

    /// Whether it was bound to just `unders`, as they are made.
    pub(crate) fn matches(&self, unders: &[&Under]) -> bool {
        self.under.len() == unders.len()
            && self
                .under
                .iter()
                .zip(unders)
                .all(|(&(key, count), under)| key == under.key && count == under.points.len())
    }

    /// How many corners it binds.
    #[cfg(test)]
    pub(crate) fn bound(&self) -> usize {
        self.binds.len()
    }

    /// Moves each bound particle of `x` lying less than [`GAP`] outside
    /// its place on `unders` out to it (and its `previous` place with it,
    /// so the move gives it no speed). Returns how many moved.
    pub(crate) fn keep_out(
        &self,
        x: &mut [Vec3],
        previous: &mut [Vec3],
        unders: &[&Under],
        scale: f32,
    ) -> usize {
        let (gap, slid) = (GAP * scale, SLID * scale);
        let mut moved = 0;
        for bind in &self.binds {
            let (particle, Some(under)) =
                (bind.particle as usize, unders.get(usize::from(bind.under)))
            else {
                continue;
            };
            let [Some(&a), Some(&b), Some(&c)] =
                bind.triangle.map(|k| under.points.get(k as usize))
            else {
                continue;
            };
            let Some(normal) = (b - a).cross(c - a).try_normalize() else {
                continue;
            };
            let Some(at) = x.get(particle).copied() else {
                continue;
            };
            let on = a * bind.bary.x + b * bind.bary.y + c * bind.bary.z;
            let out = (at - on).dot(normal);
            if out >= gap || (at - on - normal * out).length() > slid {
                continue;
            }
            let push = normal * (gap - out);
            x[particle] += push;
            if let Some(was) = previous.get_mut(particle) {
                *was += push;
            }
            moved += 1;
        }
        moved
    }
}
