//! Trodden snow in the ground's own shape (2026-12-06, Paul: "footprints
//! are also not working either the snow should conform around the moving
//! character and appear more realistic").
//!
//! The terrain's corners are a sample apart (0.84 units on Overgrown
//! Street's yard, several units on a big forest terrain), so a print could
//! only be shaded into the snow (`weather_print` tips the normal) and the
//! corners were pressed by each unit's average: a character waist deep in
//! snow stood in a flat white sheet with a dark oval stamped behind it.
//!
//! Near the camera, wherever something has pressed the snow (the weather
//! field's channel 2, each unit's average print depth), [`Trodden::refine`]
//! splits the terrain's triangles into small ones (about [`FINE_EDGE`]
//! units a side) and marks their corners ([`FINE_MARK`] in the tangent's
//! `w`), and `vs_terrain` presses each marked corner by the print map
//! itself: footprints, the trench a walk through deep snow leaves and the
//! rims of pushed-out snow round them are real shape, which hides what's
//! below them and casts shadows. Only the triangles over trodden ground
//! (and [`SPREAD`] units round it) are split; an edge they share with a
//! triangle that isn't split (or with the next chunk) keeps only its two
//! corners, so the surface stays watertight, and its corners keep the
//! coarse pressing. Each split mesh is kept until the ground it covers is
//! trodden differently, the chunk changes, or it isn't drawn for a while.

use std::collections::hash_map::DefaultHasher;
use std::collections::{HashMap, HashSet};
use std::hash::{Hash, Hasher};
use std::sync::Arc;

use axcenity_render::glam::{Vec2, Vec3, Vec4};
use axcenity_render::{DrawList, MeshSource, Shape, WeatherField};

/// How far from the camera (level, units) trodden ground is split.
const REACH: f32 = 28.0;
/// The least a field unit's average print depth (a share of the snow's
/// depth) counts as trodden.
const TRODDEN: f32 = 0.004;
/// Field units round each trodden one also split, so a print's rim and
/// the coarse corners' pressing never reach the edge of what's split.
const SPREAD: i32 = 2;
/// What's split grows in blocks this many units square, so a walk splits a
/// chunk again only every few units, not at every step.
const BLOCK: i32 = 4;
/// About how long a split triangle's edges are (units), the most pieces an
/// edge is split into, and the most triangles split meshes have in all.
const FINE_EDGE: f32 = 0.16;
const MOST_SPLITS: u32 = 12;
const MOST_TRIANGLES: usize = 400_000;
/// Frames a split mesh is kept while it isn't drawn.
const KEEP_FRAMES: u64 = 120;
/// What a split corner carries in its tangent's `w` (terrain.wgsl's
/// `TERRAIN_FINE`); every other corner has the renderer's no-tangent `w` of 1.
pub(super) const FINE_MARK: f32 = 2.0;
const COARSE: [f32; 4] = [1.0, 0.0, 0.0, 1.0];

/// A host's split terrain meshes, by the chunk mesh they were split from.
#[derive(Default)]
pub(super) struct Trodden {
    frame: u64,
    kept: HashMap<u64, Kept>,
    /// Each chunk mesh's level box (its own space), by key: its version
    /// and the frame it was last seen, so its corners are read once.
    boxes: HashMap<u64, (u64, u64, Vec2, Vec2)>,
}

impl std::fmt::Debug for Trodden {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Trodden ({} meshes)", self.kept.len())
    }
}

struct Kept {
    version: u64,
    ground: u64,
    used: u64,
    mesh: Arc<SplitMesh>,
}

impl Trodden {
    /// Swaps each terrain chunk in `list` that has trodden ground (by
    /// `field`) near the camera for its split mesh.
    pub(super) fn refine(&mut self, list: &mut DrawList, field: &WeatherField) {
        self.frame += 1;
        let frame = self.frame;
        let cells = trodden_cells(field, list.camera.position);
        if !cells.is_empty() {
            let mut budget = MOST_TRIANGLES;
            for item in &mut list.items {
                if item.material.terrain.is_none() {
                    continue;
                }
                let Shape::Mesh(source) = &item.shape else {
                    continue;
                };
                // Chunks are only ever moved, never turned or stretched.
                let t = item.transform;
                if t.x_axis != Vec4::X || t.y_axis != Vec4::Y || t.z_axis != Vec4::Z {
                    continue;
                }
                let offset = t.w_axis.truncate();
                let (key, version) = (source.key(), source.version());
                let held = self
                    .boxes
                    .get(&key)
                    .filter(|held| held.0 == version)
                    .map(|held| (held.2, held.3));
                let (low, high) = held.unwrap_or_else(|| level_box(source.as_ref()));
                self.boxes.insert(key, (version, frame, low, high));
                let offset2 = Vec2::new(offset.x, offset.z);
                let mine = cells_over(low + offset2, high + offset2, &cells);
                if mine.is_empty() {
                    continue;
                }
                let ground = {
                    let mut hasher = DefaultHasher::new();
                    mine.hash(&mut hasher);
                    hasher.finish()
                };
                let kept = match self.kept.get_mut(&key) {
                    Some(kept) if kept.version == version && kept.ground == ground => kept,
                    _ => {
                        let set: HashSet<(i32, i32)> = mine.into_iter().collect();
                        let Some(mesh) = split(source.as_ref(), offset, &set, ground, budget)
                        else {
                            continue;
                        };
                        self.kept.insert(
                            key,
                            Kept {
                                version,
                                ground,
                                used: frame,
                                mesh: Arc::new(mesh),
                            },
                        );
                        self.kept.get_mut(&key).expect("just kept")
                    }
                };
                kept.used = frame;
                budget = budget.saturating_sub(kept.mesh.indices.len() / 3);
                item.shape = Shape::Mesh(kept.mesh.clone());
            }
        }
        self.kept.retain(|_, kept| frame - kept.used < KEEP_FRAMES);
        self.boxes.retain(|_, held| frame - held.1 < KEEP_FRAMES);
    }
}

/// The world's unit cells within [`REACH`] of `camera` that are trodden
/// (and [`SPREAD`] round them, out to whole [`BLOCK`]s), by the field's
/// average print depths.
fn trodden_cells(field: &WeatherField, camera: Vec3) -> HashSet<(i32, i32)> {
    let mut cells = HashSet::new();
    let mut blocks = HashSet::new();
    if field.prints.is_none() || field.cell_size != 1.0 {
        return cells;
    }
    let side = field.size as i32;
    let origin = [field.origin[0] as i32, field.origin[1] as i32];
    for gz in 0..side {
        for gx in 0..side {
            if super::pressed_of(field.cells[(gz * side + gx) as usize][2]) < TRODDEN {
                continue;
            }
            let (x, z) = (origin[0] + gx, origin[1] + gz);
            let away = Vec2::new(x as f32 + 0.5 - camera.x, z as f32 + 0.5 - camera.z).length();
            if away > REACH {
                continue;
            }
            for dz in -SPREAD..=SPREAD {
                for dx in -SPREAD..=SPREAD {
                    blocks.insert(((x + dx).div_euclid(BLOCK), (z + dz).div_euclid(BLOCK)));
                }
            }
        }
    }
    for (bx, bz) in blocks {
        for z in 0..BLOCK {
            for x in 0..BLOCK {
                cells.insert((bx * BLOCK + x, bz * BLOCK + z));
            }
        }
    }
    cells
}

/// A mesh's box seen from above (X and Z), in its own space.
fn level_box(source: &dyn MeshSource) -> (Vec2, Vec2) {
    let (mut low, mut high) = (Vec2::splat(f32::MAX), Vec2::splat(f32::MIN));
    for p in source.positions() {
        let at = Vec2::new(p[0], p[2]);
        low = low.min(at);
        high = high.max(at);
    }
    (low, high)
}

/// The trodden cells a mesh whose level box (in the world) runs from
/// `low` to `high` lies over, in order.
fn cells_over(low: Vec2, high: Vec2, cells: &HashSet<(i32, i32)>) -> Vec<(i32, i32)> {
    if low.x > high.x {
        return Vec::new();
    }
    let mut mine: Vec<(i32, i32)> = cells
        .iter()
        .copied()
        .filter(|&(x, z)| {
            x as f32 + 1.0 > low.x
                && (x as f32) < high.x
                && z as f32 + 1.0 > low.y
                && (z as f32) < high.y
        })
        .collect();
    mine.sort_unstable();
    mine
}

/// A chunk's mesh with its triangles over trodden ground split.
pub(super) struct SplitMesh {
    key: u64,
    version: u64,
    positions: Vec<[f32; 3]>,
    normals: Vec<[f32; 3]>,
    uvs: Vec<[f32; 2]>,
    tangents: Vec<[f32; 4]>,
    indices: Vec<u32>,
}

impl MeshSource for SplitMesh {
    fn key(&self) -> u64 {
        self.key
    }
    fn positions(&self) -> &[[f32; 3]] {
        &self.positions
    }
    fn normals(&self) -> &[[f32; 3]] {
        &self.normals
    }
    fn uvs(&self) -> &[[f32; 2]] {
        &self.uvs
    }
    fn tangents(&self) -> &[[f32; 4]] {
        &self.tangents
    }
    fn indices(&self) -> &[u32] {
        &self.indices
    }
    fn version(&self) -> u64 {
        self.version
    }
}

/// Splits each triangle of `source` (moved by `offset`) that lies over one
/// of `cells` into `k × k` (its edges `k` pieces, about [`FINE_EDGE`] long),
/// keeping at most `budget` triangles from splitting. `None` if none is.
fn split(
    source: &dyn MeshSource,
    offset: Vec3,
    cells: &HashSet<(i32, i32)>,
    ground: u64,
    budget: usize,
) -> Option<SplitMesh> {
    let positions = source.positions();
    let normals = source.normals();
    let uvs = source.uvs();
    let indices = source.indices();
    if normals.len() != positions.len() || !indices.len().is_multiple_of(3) {
        return None;
    }
    let corner = |i: u32| Vec3::from(positions[i as usize]);
    let triangles = indices.len() / 3;
    // Which triangles lie over trodden ground: any unit cell their box
    // touches.
    let mut chosen = vec![false; triangles];
    let mut longest: f32 = 0.0;
    for (t, chose) in chosen.iter_mut().enumerate() {
        let [a, b, c] = [indices[3 * t], indices[3 * t + 1], indices[3 * t + 2]].map(corner);
        let low = a.min(b).min(c) + offset;
        let high = a.max(b).max(c) + offset;
        let over = (low.x.floor() as i32..=high.x.floor() as i32).any(|x| {
            (low.z.floor() as i32..=high.z.floor() as i32).any(|z| cells.contains(&(x, z)))
        });
        if over {
            *chose = true;
            longest = longest
                .max((b - a).length())
                .max((c - b).length())
                .max((a - c).length());
        }
    }
    let count = chosen.iter().filter(|&&chose| chose).count();
    if count == 0 {
        return None;
    }
    let mut k = ((longest / FINE_EDGE).ceil() as u32).clamp(2, MOST_SPLITS);
    while k > 2 && count * (k * k) as usize > budget {
        k -= 1;
    }
    if count * (k * k) as usize > budget.max(count * 4) {
        return None;
    }
    // An edge is shared when both its triangles are split; an edge of a
    // split triangle that isn't (its other triangle isn't split, or it's
    // on the chunk's side) keeps its two corners only.
    let edge = |a: u32, b: u32| (a.min(b), a.max(b));
    let mut split_edges: HashMap<(u32, u32), u8> = HashMap::new();
    let mut all_edges: HashMap<(u32, u32), u8> = HashMap::new();
    for t in 0..triangles {
        let tri = [indices[3 * t], indices[3 * t + 1], indices[3 * t + 2]];
        for e in 0..3 {
            let key = edge(tri[e], tri[(e + 1) % 3]);
            *all_edges.entry(key).or_default() += 1;
            if chosen[t] {
                *split_edges.entry(key).or_default() += 1;
            }
        }
    }
    let shared = |a: u32, b: u32| {
        let key = edge(a, b);
        split_edges.get(&key).copied().unwrap_or(0) >= 2 && all_edges.get(&key).copied() == Some(2)
    };
    // A corner of the chunk's own is fine (pressed by the print map) when
    // every triangle round it is split and no kept edge ends at it.
    let mut fine = vec![true; positions.len()];
    let mut used = vec![false; positions.len()];
    for t in 0..triangles {
        let tri = [indices[3 * t], indices[3 * t + 1], indices[3 * t + 2]];
        for e in 0..3 {
            used[tri[e] as usize] = true;
            if !chosen[t] || !shared(tri[e], tri[(e + 1) % 3]) {
                fine[tri[e] as usize] = false;
                fine[tri[(e + 1) % 3] as usize] = false;
            }
        }
    }
    let mark = |fine: bool| {
        if fine {
            [0.0, 0.0, 0.0, FINE_MARK]
        } else {
            COARSE
        }
    };
    let mut mesh = SplitMesh {
        key: {
            let mut hasher = DefaultHasher::new();
            ("trodden terrain", source.key(), ground).hash(&mut hasher);
            (hasher.finish() & !(1 << 63)) | 1 << 62
        },
        version: source.version(),
        positions: positions.to_vec(),
        normals: normals.to_vec(),
        uvs: if uvs.len() == positions.len() {
            uvs.to_vec()
        } else {
            vec![[0.0; 2]; positions.len()]
        },
        tangents: (0..positions.len())
            .map(|i| mark(fine[i] && used[i]))
            .collect(),
        indices: Vec::with_capacity(indices.len() + count * (k * k) as usize * 3),
    };
    // Corners on a shared edge, by the edge and the steps from its lower
    // corner, so both triangles use the same ones.
    let mut on_edges: HashMap<(u32, u32, u32), u32> = HashMap::new();
    let add = |mesh: &mut SplitMesh, tri: [u32; 3], w: [f32; 3]| -> u32 {
        let mix3 = |values: [[f32; 3]; 3]| {
            Vec3::from(values[0]) * w[0]
                + Vec3::from(values[1]) * w[1]
                + Vec3::from(values[2]) * w[2]
        };
        let get3 = |list: &[[f32; 3]]| tri.map(|i| list[i as usize]);
        let position = mix3(get3(&mesh.positions));
        let normal = mix3(get3(&mesh.normals)).normalize_or(Vec3::Y);
        let uv = tri.map(|i| Vec2::from(mesh.uvs[i as usize]));
        let uv = uv[0] * w[0] + uv[1] * w[1] + uv[2] * w[2];
        mesh.positions.push(position.to_array());
        mesh.normals.push(normal.to_array());
        mesh.uvs.push(uv.to_array());
        mesh.tangents.push(mark(true));
        mesh.positions.len() as u32 - 1
    };
    for t in 0..triangles {
        let tri = [indices[3 * t], indices[3 * t + 1], indices[3 * t + 2]];
        if !chosen[t] {
            mesh.indices.extend_from_slice(&tri);
            continue;
        }
        // The corner at (a, b): a steps toward tri[1], b toward tri[2].
        let mut interior: HashMap<(u32, u32), u32> = HashMap::new();
        let mut point = |mesh: &mut SplitMesh, a: u32, b: u32| -> u32 {
            let c = k - a - b;
            let steps = [c, a, b];
            let zeros = steps.iter().filter(|&&s| s == 0).count();
            if zeros == 2 {
                let at = steps.iter().position(|&s| s == k).expect("a corner");
                return tri[at];
            }
            if zeros == 1 {
                // On the edge between the two corners whose steps aren't 0.
                let off = steps.iter().position(|&s| s == 0).expect("an edge");
                let (i, j) = ((off + 1) % 3, (off + 2) % 3);
                let (vi, vj) = (tri[i], tri[j]);
                // Steps from vi toward vj.
                let along = steps[j];
                if !shared(vi, vj) {
                    // A kept edge: its pieces fall to its nearer corner.
                    return if 2 * along <= k { vi } else { vj };
                }
                let (low, from_low) = if vi < vj {
                    (vi, along)
                } else {
                    (vj, k - along)
                };
                let high = vi.max(vj);
                if let Some(&index) = on_edges.get(&(low, high, from_low)) {
                    return index;
                }
                let w = [c as f32, a as f32, b as f32].map(|s| s / k as f32);
                let index = add(mesh, tri, w);
                on_edges.insert((low, high, from_low), index);
                return index;
            }
            *interior.entry((a, b)).or_insert_with(|| {
                let w = [c as f32, a as f32, b as f32].map(|s| s / k as f32);
                add(mesh, tri, w)
            })
        };
        for a in 0..k {
            for b in 0..k - a {
                let p = point(&mut mesh, a, b);
                let q = point(&mut mesh, a + 1, b);
                let r = point(&mut mesh, a, b + 1);
                if p != q && q != r && r != p {
                    mesh.indices.extend_from_slice(&[p, q, r]);
                }
                if a + b + 1 < k {
                    let s = point(&mut mesh, a + 1, b + 1);
                    if q != s && s != r && r != q {
                        mesh.indices.extend_from_slice(&[q, s, r]);
                    }
                }
            }
        }
    }
    Some(mesh)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A flat grid of `n × n` cells a unit apart, split from (x, z+1) to
    /// (x+1, z) as terrain chunks are.
    struct Grid {
        positions: Vec<[f32; 3]>,
        normals: Vec<[f32; 3]>,
        uvs: Vec<[f32; 2]>,
        indices: Vec<u32>,
    }

    impl Grid {
        fn new(n: u32) -> Self {
            let mut grid = Grid {
                positions: Vec::new(),
                normals: Vec::new(),
                uvs: Vec::new(),
                indices: Vec::new(),
            };
            for z in 0..=n {
                for x in 0..=n {
                    grid.positions.push([x as f32, 0.0, z as f32]);
                    grid.normals.push([0.0, 1.0, 0.0]);
                    grid.uvs.push([x as f32 / n as f32, z as f32 / n as f32]);
                }
            }
            let at = |x: u32, z: u32| z * (n + 1) + x;
            for z in 0..n {
                for x in 0..n {
                    let (a, b, c, d) = (at(x, z), at(x, z + 1), at(x + 1, z), at(x + 1, z + 1));
                    grid.indices.extend_from_slice(&[a, b, c, b, d, c]);
                }
            }
            grid
        }
    }

    impl MeshSource for Grid {
        fn key(&self) -> u64 {
            7
        }
        fn positions(&self) -> &[[f32; 3]] {
            &self.positions
        }
        fn normals(&self) -> &[[f32; 3]] {
            &self.normals
        }
        fn uvs(&self) -> &[[f32; 2]] {
            &self.uvs
        }
        fn indices(&self) -> &[u32] {
            &self.indices
        }
    }

    fn corners(mesh: &SplitMesh, tri: &[u32]) -> [Vec3; 3] {
        [0, 1, 2].map(|e| Vec3::from(mesh.positions[tri[e] as usize]))
    }

    /// Every edge used by one triangle only, as sorted corner pairs.
    fn open_edges(indices: &[u32]) -> HashMap<(u32, u32), u32> {
        let mut edges: HashMap<(u32, u32), u32> = HashMap::new();
        for tri in indices.chunks(3) {
            for e in 0..3 {
                let (a, b) = (tri[e], tri[(e + 1) % 3]);
                *edges.entry((a.min(b), a.max(b))).or_default() += 1;
            }
        }
        edges.retain(|_, &mut count| count == 1);
        edges
    }

    #[test]
    fn trodden_triangles_split_small_and_the_mesh_stays_watertight() {
        let grid = Grid::new(8);
        let cells: HashSet<(i32, i32)> = [(3, 3), (3, 4), (4, 3), (4, 4)].into_iter().collect();
        let mesh = split(&grid, Vec3::ZERO, &cells, 1, MOST_TRIANGLES).expect("split");
        // Triangles touching the 2 × 2 trodden cells (their boxes reach one
        // cell round) split into k² each; the rest are as they were.
        assert!(mesh.indices.len() > grid.indices.len() * 4);
        let longest = mesh
            .indices
            .chunks(3)
            .map(|tri| {
                let p = corners(&mesh, tri);
                (p[1] - p[0])
                    .length()
                    .max((p[2] - p[1]).length())
                    .max((p[0] - p[2]).length())
            })
            .fold(0.0f32, f32::max);
        // The unsplit ones keep their diagonal (1.41); split ones are small.
        assert!(longest < 1.5);
        let small = mesh
            .indices
            .chunks(3)
            .filter(|tri| {
                let p = corners(&mesh, tri);
                (p[1] - p[0]).length() < 2.0 * FINE_EDGE
            })
            .count();
        assert!(small > 200, "small triangles: {small}");
        // Watertight: the only edges with one triangle are the grid's own
        // outer border, as before splitting (no T-junction leaves a slit).
        let before = open_edges(&grid.indices).len();
        let after = open_edges(&mesh.indices);
        assert_eq!(after.len(), before, "no new open edges");
        // No triangle is turned over: all still face up.
        for tri in mesh.indices.chunks(3) {
            let p = corners(&mesh, tri);
            assert!((p[1] - p[0]).cross(p[2] - p[0]).y > 0.0, "faces up");
        }
        // Corners in the middle of what's split are fine; the grid's own
        // corners far from it aren't.
        let fine = |i: usize| mesh.tangents[i][3] == FINE_MARK;
        let middle = (4 * 9 + 4) as usize;
        assert!(
            fine(middle),
            "the middle corner is pressed by the print map"
        );
        assert!(!fine(0), "a far corner keeps the coarse pressing");
        assert!(mesh.positions.len() > grid.positions.len());
        // Split corners lie on the ground the triangles did.
        assert!(mesh.positions.iter().all(|p| p[1] == 0.0));
    }

    #[test]
    fn nothing_trodden_nothing_split() {
        let grid = Grid::new(4);
        let cells: HashSet<(i32, i32)> = [(40, 40)].into_iter().collect();
        assert!(split(&grid, Vec3::ZERO, &cells, 1, MOST_TRIANGLES).is_none());
        // Moved over it, it is.
        assert!(split(&grid, Vec3::new(38.0, 0.0, 38.0), &cells, 1, MOST_TRIANGLES).is_some());
    }

    /// A field 64 units square from (-32, -32) with the units at `trodden`
    /// pressed, and an (empty) print map.
    fn field_with(trodden: &[(i32, i32)]) -> WeatherField {
        let size = 64u32;
        let mut cells = vec![[0.0; 4]; (size * size) as usize];
        for &(x, z) in trodden {
            cells[((z + 32) * size as i32 + x + 32) as usize][2] = 0.1;
        }
        WeatherField {
            origin: [-32.0, -32.0],
            cell_size: 1.0,
            size,
            cells,
            prints: Some(axcenity_render::WeatherPrints {
                fill: 0.0,
                cells: Arc::new(axcenity_render::WeatherPrintCells {
                    key: 1,
                    version: 1,
                    origin: [-32.0, -32.0],
                    cells_per_stud: 8.0,
                    size: 8,
                    cells: vec![0.0; 64],
                    row_versions: vec![1; 8],
                }),
            }),
            far: None,
            shelter: None,
        }
    }

    #[test]
    fn trodden_ground_near_the_camera_splits_in_whole_blocks() {
        let camera = Vec3::new(0.5, 2.0, 0.5);
        let cells = trodden_cells(&field_with(&[(1, 1)]), camera);
        // The unit and two round it (-1 to 3), out to whole 4-unit blocks:
        // -4 to 3 on X and Z.
        assert!(cells.contains(&(1, 1)) && cells.contains(&(-4, -4)) && cells.contains(&(3, 3)));
        assert!(!cells.contains(&(4, 1)) && !cells.contains(&(1, -5)));
        assert_eq!(cells.len(), 64);
        // A step on into the same blocks splits nothing more.
        assert_eq!(trodden_cells(&field_with(&[(1, 1), (0, 1)]), camera), cells);
        // Out of reach, or with no print map, nothing is.
        assert!(trodden_cells(&field_with(&[(30, 30)]), camera).is_empty());
        let mut bare = field_with(&[(1, 1)]);
        bare.prints = None;
        assert!(trodden_cells(&bare, camera).is_empty());
    }
}
