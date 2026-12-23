//! Cut lines: an object's mesh cut through along a plane (the Sculpt view's
//! cut line, swept away from the eye), the cut closed. **Trim** keeps the
//! part below the plane; **Split** keeps both parts, each closed, the one
//! above in a region of its own.
//!
//! Only the faces the plane goes through (or comes near) are cut: they go
//! to triangles for the fracture cut (each triangle keeping the face it
//! came from as its surface, so its material, smoothness and region come
//! back), which closes what it opens on the plane with a cap. The other
//! faces stay as they are, quads and all, and each part's vertices are
//! joined by position. The cap is flat, takes the material and region most
//! of the cut faces have, and has planar uvs.

use std::collections::HashMap;

use glam::{Vec2, Vec3};

use crate::half_edge::{EditMesh, Polygon};
use crate::{Mesh, Plane, Surface, Triangle, position_key};

/// Why a cut didn't happen.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CutError {
    /// The plane doesn't go through the mesh.
    Misses,
    /// Trim would leave nothing.
    TakesAll,
}

/// A cut's result: the mesh, and its faces' regions.
#[derive(Clone, Debug)]
pub struct CutResult {
    pub mesh: EditMesh,
    /// One per face of `mesh`.
    pub regions: Vec<u32>,
}

/// `mesh` with what's above `plane` cut away and the cut closed. `regions`
/// are its faces' (or none). Why not, if the plane misses it or would take
/// all of it.
pub fn trim(mesh: &EditMesh, regions: Option<&[u32]>, plane: Plane) -> Result<CutResult, CutError> {
    let sorted = Sorted::of(mesh, plane);
    if !sorted.crosses() {
        return Err(if sorted.below.is_empty() {
            CutError::TakesAll
        } else {
            CutError::Misses
        });
    }
    let mut out = Pieces::default();
    out.add_part(
        mesh,
        &sorted.below,
        sorted.band_below.as_ref(),
        regions,
        None,
    );
    Ok(out.finish(mesh))
}

/// `mesh` cut in two along `plane`, both parts closed; the part above it
/// becomes a new region (one more than the largest).
pub fn split(
    mesh: &EditMesh,
    regions: Option<&[u32]>,
    plane: Plane,
) -> Result<CutResult, CutError> {
    let sorted = Sorted::of(mesh, plane);
    if !sorted.crosses() || sorted.below.is_empty() && sorted.band_below.is_none() {
        return Err(CutError::Misses);
    }
    let next = regions
        .and_then(|regions| regions.iter().max())
        .map_or(1, |&largest| largest + 1);
    let mut out = Pieces::default();
    out.add_part(
        mesh,
        &sorted.below,
        sorted.band_below.as_ref(),
        regions,
        None,
    );
    out.add_part(
        mesh,
        &sorted.above,
        sorted.band_above.as_ref(),
        regions,
        Some(next),
    );
    Ok(out.finish(mesh))
}

/// A mesh's faces by where they are from a plane: wholly below, wholly
/// above, and the band of faces it goes through (or near), cut.
struct Sorted {
    below: Vec<u32>,
    above: Vec<u32>,
    band_below: Option<Mesh>,
    band_above: Option<Mesh>,
}

impl Sorted {
    fn of(mesh: &EditMesh, plane: Plane) -> Sorted {
        let length = plane.normal.length().max(1e-12);
        let (normal, offset) = (plane.normal / length, plane.offset / length);
        let positions = mesh.positions();
        let (min, max) = positions
            .iter()
            .fold((Vec3::INFINITY, Vec3::NEG_INFINITY), |(lo, hi), &p| {
                (lo.min(p), hi.max(p))
            });
        // Wider than the cut's own nearness to the plane, so whatever it
        // could count as on the plane is in the band and cut there.
        let near = 4e-5 * (max - min).max_element()
            + 16.0 * f32::EPSILON * min.abs().max(max.abs()).max_element();
        let side: Vec<i8> = positions
            .iter()
            .map(|&p| {
                let d = normal.dot(p) - offset;
                if d < -near {
                    -1
                } else if d > near {
                    1
                } else {
                    0
                }
            })
            .collect();
        let (mut below, mut above, mut band) = (Vec::new(), Vec::new(), Vec::new());
        for face in 0..mesh.face_count() as u32 {
            let corners = mesh.face_vertices(face);
            if corners.iter().all(|&v| side[v as usize] < 0) {
                below.push(face);
            } else if corners.iter().all(|&v| side[v as usize] > 0) {
                above.push(face);
            } else {
                band.push(face);
            }
        }
        let (band_below, band_above) = if band.is_empty() {
            (None, None)
        } else {
            triangles_of(mesh, &band).cut_open(plane)
        };
        Sorted {
            below,
            above,
            band_below,
            band_above,
        }
    }

    /// True if there's something on both sides.
    fn crosses(&self) -> bool {
        let below = !self.below.is_empty() || self.band_below.is_some();
        let above = !self.above.is_empty() || self.band_above.is_some();
        below && above
    }
}

/// The plane through two rays (an origin and a direction each, as a view's
/// rays through the two ends of a line), or none if they run together.
pub fn plane_through(a: (Vec3, Vec3), b: (Vec3, Vec3)) -> Option<Plane> {
    let (origin, along_a) = a;
    let across = (b.0 + b.1) - origin;
    let normal = along_a.cross(across);
    // Rays this close to one way make no plane (a line too short).
    if normal.length() <= 1e-5 * along_a.length() * across.length() {
        return None;
    }
    let normal = normal.normalize();
    Some(Plane {
        normal,
        offset: normal.dot(origin),
    })
}

/// `faces` of `mesh` cut into triangles, each corner its own vertex, each
/// triangle's surface the face it came from.
fn triangles_of(mesh: &EditMesh, faces: &[u32]) -> Mesh {
    let mut out = Mesh::default();
    for &face in faces {
        let flat = mesh.face_normal(face);
        for triangle in mesh.triangles(face) {
            let corners = triangle.map(|e| {
                let corner = *mesh.half_edge(e);
                let normal = corner.normal.try_normalize().unwrap_or(flat);
                out.push_vertex(mesh.position(corner.vertex), normal, corner.uv)
            });
            out.triangles.push(Triangle {
                corners,
                surface: Surface::Outer(face),
            });
        }
    }
    out
}

/// The parts going into the result.
#[derive(Default)]
struct Pieces {
    positions: Vec<Vec3>,
    polygons: Vec<Polygon>,
    regions: Vec<u32>,
}

impl Pieces {
    /// One closed part: `faces` of `source` as they are, and `band` (the
    /// cut faces and the cap), their vertices joined by position. Its faces
    /// keep their faces' regions, or all take `region`.
    fn add_part(
        &mut self,
        source: &EditMesh,
        faces: &[u32],
        band: Option<&Mesh>,
        regions: Option<&[u32]>,
        region: Option<u32>,
    ) {
        let region_of = |face: u32| {
            region.unwrap_or_else(|| {
                regions
                    .and_then(|regions| regions.get(face as usize))
                    .copied()
                    .unwrap_or(0)
            })
        };
        let mut index: HashMap<[u32; 3], u32> = HashMap::new();
        let mut vertex = |pieces: &mut Pieces, p: Vec3| {
            *index.entry(position_key(p)).or_insert_with(|| {
                pieces.positions.push(p);
                pieces.positions.len() as u32 - 1
            })
        };
        for &face in faces {
            let data = source.face(face);
            let mut corners = Vec::new();
            let mut uvs = Vec::new();
            let mut uvs2 = Vec::new();
            for e in source.face_half_edges(face) {
                let corner = source.half_edge(e);
                corners.push(vertex(self, source.position(corner.vertex)));
                uvs.push(corner.uv);
                uvs2.push(corner.uv2);
            }
            self.polygons.push(Polygon {
                corners,
                uvs,
                uvs2: if source.has_uv2() { uvs2 } else { Vec::new() },
                normals: Vec::new(),
                material: data.material,
                smooth: data.smooth,
            });
            self.regions.push(region_of(face));
        }
        let Some(part) = band else {
            return;
        };
        // The cap takes the material and region most of the cut faces have.
        let mut materials: HashMap<u32, usize> = HashMap::new();
        let mut kept: HashMap<u32, usize> = HashMap::new();
        for triangle in &part.triangles {
            if let Surface::Outer(face) = triangle.surface {
                *materials.entry(source.face(face).material).or_default() += 1;
                *kept.entry(region_of(face)).or_default() += 1;
            }
        }
        let most = |counts: &HashMap<u32, usize>| {
            counts
                .iter()
                .max_by_key(|&(&value, &count)| (count, std::cmp::Reverse(value)))
                .map_or(0, |(&value, _)| value)
        };
        let (cap_material, cap_region) = (most(&materials), most(&kept));
        for triangle in &part.triangles {
            let corners = triangle
                .corners
                .map(|corner| vertex(self, part.positions[corner as usize]));
            if corners[0] == corners[1] || corners[1] == corners[2] || corners[0] == corners[2] {
                continue;
            }
            let (material, smooth, region) = match triangle.surface {
                Surface::Outer(face) => {
                    let data = source.face(face);
                    (data.material, data.smooth, region_of(face))
                }
                Surface::Interior => (cap_material, false, cap_region),
            };
            self.polygons.push(Polygon {
                corners: corners.to_vec(),
                uvs: triangle
                    .corners
                    .iter()
                    .map(|&corner| part.uvs[corner as usize])
                    .collect(),
                uvs2: if source.has_uv2() {
                    vec![Vec2::ZERO; 3]
                } else {
                    Vec::new()
                },
                normals: Vec::new(),
                material,
                smooth,
            });
            self.regions.push(region);
        }
    }

    fn finish(self, source: &EditMesh) -> CutResult {
        let mut mesh = EditMesh::new(self.positions, &self.polygons);
        if let Some(angle) = source.auto_smooth() {
            mesh.set_auto_smooth(Some(angle));
        }
        // A face EditMesh::new left out would put the regions off by one.
        let regions = if mesh.face_count() == self.regions.len() {
            self.regions
        } else {
            Vec::new()
        };
        CutResult { mesh, regions }
    }
}
