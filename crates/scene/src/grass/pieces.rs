//! Where a generated model stops grass growing: under its own collision
//! pieces rather than under its box. A road is made in chunks of 64 to 128
//! units (`procedural::roads::chunks`), and a chunk on a curve or up a hill
//! has a box far bigger than the road: every sample in that box lost its
//! grass, leaving long straight-edged bare patches beside the road (Paul,
//! 2026-12-29). Each piece of a road's sweep is small and convex, so seen
//! from above it's the road itself.
//!
//! Any other model stops grass where it comes near the ground: its
//! footprint ([`footprint`]), cut into cells seen from above, the cells
//! within the lower half of its height kept. An inserted oak's box is 11 m
//! across: every sample under it lost its grass, a bare square under each
//! tree, where only its trunk stands on the ground (2026-12-29). A table
//! keeps grass between its legs, a lamp post round its foot.
//!
//! Only models already loaded are looked at, so nothing waits on a file;
//! until its model is loaded, and for a plain part, a part stops grass
//! under its box, as before.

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
/// Cells a side a model's footprint is cut into, seen from above.
const FOOTPRINT_CELLS: usize = 48;
/// Cells starting higher than this share of a model's height up from its
/// foot are left out of its footprint: a crown, a table's top, a roof
/// never stand on the ground (and grass grows up to them only).
const FOOTPRINT_UP_TO: f32 = 0.5;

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

/// One cell of a model's footprint, in the model's own 1×1×1 box (as its
/// triangles are fitted, see `Model`): the box round its triangles' parts
/// over the cell seen from above, low to high.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Cell {
    pub(super) min: Vec3,
    pub(super) max: Vec3,
}

/// Where `model`'s full triangles (not its simpler copies or its
/// `_PROXY`) come near its foot, seen from above: [`FOOTPRINT_CELLS`] a
/// side, each with the box of the triangles over it that start in the
/// lower [`FOOTPRINT_UP_TO`] of its height (a model's triangles fill its
/// box, -0.5 to 0.5). A triangle counts over each cell its box reaches.
/// Cells, not one hull: roots spread round a trunk, a table's legs, don't
/// clear a ring or a square between them.
pub(super) fn footprint(model: &Model) -> Vec<Cell> {
    let n = FOOTPRINT_CELLS;
    let mut cells: Vec<Option<Cell>> = vec![None; n * n];
    let index = |v: f32| (((v + 0.5) * n as f32).floor().max(0.0) as usize).min(n - 1);
    let side = 1.0 / n as f32;
    for primitive in &model.primitives {
        let at = |i: u32| primitive.positions.get(i as usize).map(|&p| Vec3::from(p));
        for corners in primitive.indices.chunks_exact(3) {
            let (Some(a), Some(b), Some(c)) = (at(corners[0]), at(corners[1]), at(corners[2]))
            else {
                continue;
            };
            let (low, high) = (a.min(b).min(c), a.max(b).max(c));
            if low.y > FOOTPRINT_UP_TO - 0.5 {
                continue;
            }
            for z in index(low.z)..=index(high.z) {
                for x in index(low.x)..=index(high.x) {
                    let cell_min = Vec2::new(x as f32 * side - 0.5, z as f32 * side - 0.5);
                    let Some((min, max)) = clipped_box([a, b, c], cell_min, cell_min + side) else {
                        continue;
                    };
                    let cell = &mut cells[z * n + x];
                    *cell = Some(match *cell {
                        Some(kept) => Cell {
                            min: kept.min.min(min),
                            max: kept.max.max(max),
                        },
                        None => Cell { min, max },
                    });
                }
            }
        }
    }
    cells.into_iter().flatten().collect()
}

/// The box of the part of triangle `corners` over the square `min` to
/// `max` seen from above (clipped to it edge by edge), or `None` where it
/// isn't over it: a long root's triangle counts only where it lies, not
/// over the whole box round it.
fn clipped_box(corners: [Vec3; 3], min: Vec2, max: Vec2) -> Option<(Vec3, Vec3)> {
    let mut points: Vec<Vec3> = corners.to_vec();
    // Each side of the square: keep what's inside, cut where an edge crosses.
    for (axis, bound, keep_below) in [
        (0, min.x, false),
        (0, max.x, true),
        (2, min.y, false),
        (2, max.y, true),
    ] {
        let inside = |p: Vec3| {
            if keep_below {
                p[axis] <= bound
            } else {
                p[axis] >= bound
            }
        };
        let mut kept = Vec::with_capacity(points.len() + 2);
        for i in 0..points.len() {
            let (p, q) = (points[i], points[(i + 1) % points.len()]);
            if inside(p) {
                kept.push(p);
            }
            if inside(p) != inside(q) {
                let t = (bound - p[axis]) / (q[axis] - p[axis]);
                kept.push(p + (q - p) * t);
            }
        }
        points = kept;
        if points.is_empty() {
            return None;
        }
    }
    let low = points.iter().copied().fold(Vec3::INFINITY, Vec3::min);
    let high = points.iter().copied().fold(Vec3::NEG_INFINITY, Vec3::max);
    Some((low, high))
}

/// A part's pieces in the world, and the hash of its box
/// ([`Obstacle::hash`]) so the box can be left out.
pub(super) struct PartPieces {
    pub(super) box_hash: u64,
    /// Of its MeshId and box, to tell when it changed.
    pub(super) hash: u64,
    pub(super) outlines: Vec<Outline>,
}

/// The Workspace's anchored, colliding parts drawn as models, by their
/// collision pieces or their footprints, kept between frames like
/// [`Obstacles`](axcenity_procedural::obstacles::Obstacles).
#[derive(Default)]
pub(super) struct PieceCovers {
    read_for: Option<(u64, u64)>,
    parts: Vec<InstanceId>,
    /// Per part: the revision it was read at, its pieces (`None` for a
    /// part with none, or whose model isn't loaded yet), and whether that
    /// was settled (its model was loaded, or will never be).
    kept: HashMap<InstanceId, (u64, Option<Arc<PartPieces>>, bool)>,
    /// Each loaded model's footprint, by [`Model::key`].
    footprints: HashMap<u64, Arc<Vec<Cell>>>,
}

impl PieceCovers {
    /// Every such part's pieces, read again where parts changed.
    pub(super) fn update(&mut self, world: &World, assets: &Assets) -> Vec<Arc<PartPieces>> {
        let workspace = world.workspace();
        let key = (world.identity(), world.structure_version_of(workspace));
        if self.read_for != Some(key) {
            if self.read_for.map(|(identity, _)| identity) != Some(key.0) {
                self.kept.clear();
                self.footprints.clear();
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
                    .is_some_and(|mesh| !mesh.trim().is_empty())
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
                Some((seen, pieces, true)) if *seen == revision => pieces.clone(),
                // Not loaded when last looked at: look again once it is.
                Some((seen, None, false)) if *seen == revision && loading(assets, instance) => None,
                _ => {
                    let settled = !loading(assets, instance);
                    let pieces = pieces_of(instance, assets, &mut self.footprints).map(Arc::new);
                    self.kept.insert(id, (revision, pieces.clone(), settled));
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
/// the assets as it's made, a file's is read on a thread).
fn loading(assets: &Assets, instance: &axcenity_core::Instance) -> bool {
    matches!(assets.model_slot(mesh_id(instance)), Slot::Loading)
}

/// The part's outlines: its model's collision pieces if it has them (a
/// road's chunk), else its model's [`footprint`].
fn pieces_of(
    instance: &axcenity_core::Instance,
    assets: &Assets,
    footprints: &mut HashMap<u64, Arc<Vec<Cell>>>,
) -> Option<PartPieces> {
    let obstacle = Obstacle::of(instance)?;
    let model = model_now(assets, instance)?;
    let size = obstacle.half * 2.0;
    let to_world = |c: Vec3| obstacle.center + obstacle.rotation * (c * size);
    let outlines: Vec<Outline> = if !model.collision.is_empty() {
        if model.collision.len() > MOST_PIECES {
            return None;
        }
        model
            .collision
            .iter()
            .filter_map(|piece| {
                let corners: Vec<Vec3> = piece.iter().map(|&c| to_world(Vec3::from(c))).collect();
                Outline::of(&corners)
            })
            .collect()
    } else {
        let cells = footprints
            .entry(model.key())
            .or_insert_with(|| Arc::new(footprint(&model)))
            .clone();
        cells
            .iter()
            .filter_map(|cell| {
                let corners: Vec<Vec3> = (0..8)
                    .map(|i| {
                        let pick = |bit: usize, a: f32, b: f32| if i & bit == 0 { a } else { b };
                        to_world(Vec3::new(
                            pick(1, cell.min.x, cell.max.x),
                            pick(2, cell.min.y, cell.max.y),
                            pick(4, cell.min.z, cell.max.z),
                        ))
                    })
                    .collect();
                // Only what reaches up out of the ground: a root or a
                // sunk trunk's foot just under it would clear a strip of
                // grass over it (the column looked at starts `UNDER` the
                // ground).
                Outline::of(&corners).map(|mut outline| {
                    outline.high -= super::UNDER;
                    outline
                })
            })
            .collect()
    };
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
    use axcenity_assets::{ModelMaterial, Primitive};
    use axcenity_core::{ClassName, Vector3};

    /// A box's triangles from `min` to `max`, added to `positions` and
    /// `indices`.
    fn cube(min: Vec3, max: Vec3, positions: &mut Vec<[f32; 3]>, indices: &mut Vec<u32>) {
        let first = positions.len() as u32;
        for i in 0..8 {
            let pick = |bit: usize, a: f32, b: f32| if i & bit == 0 { a } else { b };
            positions.push([
                pick(1, min.x, max.x),
                pick(2, min.y, max.y),
                pick(4, min.z, max.z),
            ]);
        }
        for face in [
            [0, 2, 3, 1],
            [4, 5, 7, 6],
            [0, 1, 5, 4],
            [2, 6, 7, 3],
            [0, 4, 6, 2],
            [1, 3, 7, 5],
        ] {
            let [a, b, c, d] = face.map(|k| first + k);
            indices.extend([a, b, c, a, c, d]);
        }
    }

    /// A tree's shape: a trunk 1 unit across and 10 high under a crown 10
    /// across, its lowest boughs 4 units up.
    fn tree() -> Model {
        let (mut positions, mut indices) = (Vec::new(), Vec::new());
        cube(
            Vec3::new(-0.5, 0.0, -0.5),
            Vec3::new(0.5, 10.0, 0.5),
            &mut positions,
            &mut indices,
        );
        cube(
            Vec3::new(-5.0, 4.0, -5.0),
            Vec3::new(5.0, 10.0, 5.0),
            &mut positions,
            &mut indices,
        );
        let normals = vec![[0.0, 1.0, 0.0]; positions.len()];
        let primitive = Primitive::new(
            positions,
            normals,
            Vec::new(),
            indices,
            ModelMaterial::default(),
        );
        Model::from_primitives(vec![primitive]).unwrap()
    }

    #[test]
    fn a_model_s_footprint_is_where_it_stands_on_the_ground_not_its_box() {
        let cells = footprint(&tree());
        // The trunk is a tenth of the model across (-0.05 to 0.05): what
        // comes down to its foot is over it alone. The crown's cells start
        // 0.4 of its height up (-0.1), clear of the grass.
        let side = 1.0 / FOOTPRINT_CELLS as f32;
        let (low, high): (Vec<&Cell>, Vec<&Cell>) = cells.iter().partition(|c| c.min.y < -0.3);
        assert!(!low.is_empty());
        for cell in low {
            assert!(
                cell.min.x >= -0.05 - side && cell.max.x <= 0.05 + side,
                "{cell:?}"
            );
            assert!(
                cell.min.z >= -0.05 - side && cell.max.z <= 0.05 + side,
                "{cell:?}"
            );
            assert!(cell.min.y <= -0.49, "{cell:?}: down to its foot");
        }
        assert!(high.iter().all(|c| c.min.y >= -0.11), "{high:?}");
    }

    #[test]
    fn grass_under_a_tree_part_stops_only_round_its_trunk() {
        let assets = Assets::default();
        assets.insert("assets/trees/Test.glb", tree());
        let mut world = World::new();
        let part = world.create(ClassName::MeshPart).unwrap();
        world.set_parent(part, Some(world.workspace())).unwrap();
        for (name, value) in [
            ("MeshId", Value::String("assets/trees/Test.glb".into())),
            ("Size", Value::Vector3(Vector3::new(20.0, 20.0, 20.0))),
            ("Position", Value::Vector3(Vector3::new(30.0, 10.0, 0.0))),
            ("Anchored", Value::Bool(true)),
            ("CanCollide", Value::Bool(true)),
        ] {
            world.set_property(part, name, value).unwrap();
        }
        let mut covers = PieceCovers::default();
        let pieces = covers.update(&world, &assets);
        assert_eq!(pieces.len(), 1, "the tree stops grass by its footprint");
        let box_hash = Obstacle::of(world.get(part).unwrap()).unwrap().hash;
        assert_eq!(pieces[0].box_hash, box_hash, "in place of its box");
        // The trunk is 2 units across at the box's middle, on the ground
        // (y 0): covered there, not 3 units out under the crown.
        let column = (-0.25, 0.5);
        let covered = |at: Vec2| pieces[0].outlines.iter().any(|o| o.covers(at, column, 0.0));
        assert!(covered(Vec2::new(30.0, 0.0)));
        assert!(!covered(Vec2::new(33.0, 0.0)));
        assert!(!covered(Vec2::new(30.0, -8.0)));
        // Read again only when it changes: the same pieces.
        assert!(Arc::ptr_eq(&covers.update(&world, &assets)[0], &pieces[0]));
    }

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
