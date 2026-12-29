//! Where a generated model stops grass growing: under its own collision
//! pieces rather than under its box. A road is made in chunks of 64 to 128
//! units (`procedural::roads::chunks`), and a chunk on a curve or up a hill
//! has a box far bigger than the road: every sample in that box lost its
//! grass, leaving long straight-edged bare patches beside the road (Paul,
//! 2026-12-29). Each piece of a road's sweep is small and convex, so seen
//! from above it's the road itself.
//!
//! Only runtime models (`:runtime/...`, made by a generator, already
//! loaded) are looked at, so nothing waits on a file; a part with none of
//! its own pieces stops grass under its box, as before.

use std::collections::{HashMap, HashSet};
use std::hash::{Hash, Hasher};
use std::sync::Arc;

use axcenity_assets::{Assets, Model, Slot};
use axcenity_core::{InstanceId, Value, World};
use axcenity_procedural::obstacles::Obstacle;
use axcenity_render::glam::{Vec2, Vec3};

/// A part's pieces past this many stop grass under its box instead, so an
/// imported model cut into thousands doesn't hold up a frame.
const MOST_PIECES: usize = 20_000;

/// One convex piece seen from above: its outline anticlockwise, the box of
/// that and the heights it spans.
#[derive(Clone, Debug)]
pub(super) struct Outline {
    pub(super) corners: Vec<Vec2>,
    pub(super) min: Vec2,
    pub(super) max: Vec2,
    pub(super) low: f32,
    pub(super) high: f32,
}

impl Outline {
    fn of(corners: &[Vec3]) -> Option<Outline> {
        let flat: Vec<Vec2> = corners.iter().map(|c| Vec2::new(c.x, c.z)).collect();
        let hull = convex_hull(flat);
        if hull.len() < 3 {
            return None;
        }
        let (min, max) = hull
            .iter()
            .fold((Vec2::INFINITY, Vec2::NEG_INFINITY), |(min, max), &p| {
                (min.min(p), max.max(p))
            });
        let (low, high) = corners
            .iter()
            .fold((f32::INFINITY, f32::NEG_INFINITY), |(low, high), c| {
                (low.min(c.y), high.max(c.y))
            });
        Some(Outline {
            corners: hull,
            min,
            max,
            low,
            high,
        })
    }

    /// Whether the upright column at `at` from `heights.0` to `heights.1`
    /// passes through the piece grown by `margin` across.
    pub(super) fn covers(&self, at: Vec2, heights: (f32, f32), margin: f32) -> bool {
        if heights.1 < self.low || heights.0 > self.high {
            return false;
        }
        if at.x < self.min.x - margin
            || at.y < self.min.y - margin
            || at.x > self.max.x + margin
            || at.y > self.max.y + margin
        {
            return false;
        }
        self.distance(at) <= margin
    }

    /// How far `at` is from the piece seen from above: 0 inside it
    /// (inside each edge: anticlockwise, the inside is on the left).
    pub(super) fn distance(&self, at: Vec2) -> f32 {
        self.edge(at).max(0.0)
    }

    /// How far `at` is from the piece's edge seen from above, below 0
    /// inside it: minus how far in from its nearest edge.
    pub(super) fn edge(&self, at: Vec2) -> f32 {
        let n = self.corners.len();
        let mut inside = true;
        let mut nearest = f32::INFINITY;
        for i in 0..n {
            let (a, b) = (self.corners[i], self.corners[(i + 1) % n]);
            let way = b - a;
            if way.perp_dot(at - a) < 0.0 {
                inside = false;
            }
            let t = ((at - a).dot(way) / way.length_squared().max(1e-12)).clamp(0.0, 1.0);
            nearest = nearest.min((a + way * t).distance(at));
        }
        if inside { -nearest } else { nearest }
    }
}

/// The convex hull of `points`, anticlockwise (Andrew's monotone chain).
fn convex_hull(mut points: Vec<Vec2>) -> Vec<Vec2> {
    points.sort_by(|a, b| a.x.total_cmp(&b.x).then(a.y.total_cmp(&b.y)));
    points.dedup_by(|a, b| a.distance_squared(*b) < 1e-10);
    if points.len() < 3 {
        return points;
    }
    let turn = |o: Vec2, a: Vec2, b: Vec2| (a - o).perp_dot(b - o);
    let mut hull: Vec<Vec2> = Vec::with_capacity(points.len() * 2);
    for pass in 0..2 {
        let start = hull.len();
        let ordered: Box<dyn Iterator<Item = &Vec2>> = if pass == 0 {
            Box::new(points.iter())
        } else {
            Box::new(points.iter().rev())
        };
        for &p in ordered {
            while hull.len() >= start + 2
                && turn(hull[hull.len() - 2], hull[hull.len() - 1], p) <= 0.0
            {
                hull.pop();
            }
            hull.push(p);
        }
        hull.pop();
    }
    hull
}

/// A part's pieces in the world, and the hash of its box
/// ([`Obstacle::hash`]) so the box can be left out.
pub(super) struct PartPieces {
    pub(super) box_hash: u64,
    /// Of its MeshId and box, to tell when it changed.
    pub(super) hash: u64,
    pub(super) outlines: Vec<Outline>,
}

/// The Workspace's anchored, colliding parts drawn as runtime models with
/// collision pieces, kept between frames like [`Obstacles`](axcenity_procedural::obstacles::Obstacles).
#[derive(Default)]
pub(super) struct PieceCovers {
    read_for: Option<(u64, u64)>,
    parts: Vec<InstanceId>,
    /// Per part: the revision it was read at and its pieces (`None` for a
    /// part with none of its own, or whose model isn't loaded yet).
    kept: HashMap<InstanceId, (u64, Option<Arc<PartPieces>>)>,
}

impl PieceCovers {
    /// Every such part's pieces, read again where parts changed.
    pub(super) fn update(&mut self, world: &World, assets: &Assets) -> Vec<Arc<PartPieces>> {
        let workspace = world.workspace();
        let key = (world.identity(), world.structure_version_of(workspace));
        if self.read_for != Some(key) {
            if self.read_for.map(|(identity, _)| identity) != Some(key.0) {
                self.kept.clear();
            }
            self.read_for = Some(key);
            self.parts = world.all_below(workspace, |class| {
                class == axcenity_core::ClassName::MeshPart
            });
            self.parts.retain(|&id| {
                world
                    .get(id)
                    .and_then(|part| part.property("MeshId"))
                    .and_then(Value::as_str)
                    .is_some_and(|mesh| mesh.starts_with(":runtime/"))
            });
            let parts: HashSet<InstanceId> = self.parts.iter().copied().collect();
            self.kept.retain(|id, _| parts.contains(id));
        }
        let mut out = Vec::new();
        for &id in &self.parts {
            let Some(instance) = world.get(id) else {
                continue;
            };
            let revision = instance.revision();
            let fresh = match self.kept.get(&id) {
                Some((seen, Some(pieces))) if *seen == revision => Some(pieces.clone()),
                // Not loaded when last looked at: look again.
                Some((seen, None)) if *seen == revision && !loading(assets, instance) => None,
                _ => {
                    let pieces = pieces_of(instance, assets).map(Arc::new);
                    self.kept.insert(id, (revision, pieces.clone()));
                    pieces
                }
            };
            out.extend(fresh);
        }
        out
    }
}

fn mesh_id(instance: &axcenity_core::Instance) -> &str {
    instance
        .property("MeshId")
        .and_then(Value::as_str)
        .unwrap_or_default()
}

/// The part's model if it's loaded, never waiting for it.
fn model_now(assets: &Assets, instance: &axcenity_core::Instance) -> Option<Arc<Model>> {
    match assets.model_slot(mesh_id(instance)) {
        Slot::Ready(model) => Some(model),
        _ => None,
    }
}

/// Whether the part's model may still turn up (a runtime model is put in
/// the assets as it's made, so this is rare).
fn loading(assets: &Assets, instance: &axcenity_core::Instance) -> bool {
    matches!(assets.model_slot(mesh_id(instance)), Slot::Loading)
}

fn pieces_of(instance: &axcenity_core::Instance, assets: &Assets) -> Option<PartPieces> {
    let obstacle = Obstacle::of(instance)?;
    let model = model_now(assets, instance)?;
    if model.collision.is_empty() || model.collision.len() > MOST_PIECES {
        return None;
    }
    let size = obstacle.half * 2.0;
    let outlines: Vec<Outline> = model
        .collision
        .iter()
        .filter_map(|piece| {
            let corners: Vec<Vec3> = piece
                .iter()
                .map(|&c| obstacle.center + obstacle.rotation * (Vec3::from(c) * size))
                .collect();
            Outline::of(&corners)
        })
        .collect();
    if outlines.is_empty() {
        return None;
    }
    let mut hasher = std::hash::DefaultHasher::new();
    obstacle.hash.hash(&mut hasher);
    mesh_id(instance).hash(&mut hasher);
    Some(PartPieces {
        box_hash: obstacle.hash,
        hash: hasher.finish(),
        outlines,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_convex_outline_covers_inside_and_its_margin_only() {
        let corners = [
            Vec3::new(0.0, 0.0, 0.0),
            Vec3::new(4.0, 0.0, 0.0),
            Vec3::new(4.0, 1.0, 2.0),
            Vec3::new(0.0, 1.0, 2.0),
            Vec3::new(2.0, 0.5, 1.0),
        ];
        let outline = Outline::of(&corners).unwrap();
        assert_eq!(outline.corners.len(), 4);
        let column = (0.0, 0.5);
        assert_eq!(outline.distance(Vec2::new(2.0, 1.0)), 0.0);
        assert!((outline.edge(Vec2::new(2.0, 0.5)) + 0.5).abs() < 1e-5);
        assert!((outline.distance(Vec2::new(2.0, 2.4)) - 0.4).abs() < 1e-5);
        assert!((outline.distance(Vec2::new(5.0, 3.0)) - 2f32.sqrt()).abs() < 1e-5);
        assert!(outline.covers(Vec2::new(2.0, 1.0), column, 0.0));
        assert!(!outline.covers(Vec2::new(2.0, 2.4), column, 0.0));
        assert!(outline.covers(Vec2::new(2.0, 2.4), column, 0.5));
        assert!(
            !outline.covers(Vec2::new(2.0, 1.0), (2.0, 3.0), 0.0),
            "above it"
        );
    }
}
