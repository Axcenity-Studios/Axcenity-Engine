//! Painted parts: a part with a `SurfacePaint` (and at least one
//! `PaintLayer` and some paint) is drawn by the terrain pipeline, its own
//! look as the first layer and the PaintLayers blended over it by the
//! SurfacePaint's mask (`core::surface_paint`).
//!
//! The part's own draw items are made first, as ever; each is then made
//! again as a painted item ([`paint_part`]):
//!
//! - **Its mesh**, at the part's size in the part's frame (its middle,
//!   turned with it), so the item's transform only turns and moves it and
//!   the layers, placed in that frame (`TerrainLayers::on_mesh`), tile along
//!   each side and go where the part goes. Each triangle is on the side of
//!   the mask's box it faces most ([`Face::facing`]); corners shared by
//!   triangles on two sides are split.
//! - **Its weights**: each side's stretch of the mask that the mesh covers
//!   is copied into one texture (an atlas), with a texel of edge round each
//!   so they don't bleed into each other, and the mesh's texture
//!   coordinates point into it. Between texels the weights blend, so the
//!   paint is as fine as `Detail` whatever the mesh's corners. A part too big
//!   for [`MOST_TEXELS`] at its `Detail` is drawn coarser (still kept fine).
//! - **Its own look**, in the tangents' `xy`: its texture coordinates as
//!   its material placed them (tiled by `TileSize`, turned, offset), read by
//!   the first layer (`TerrainLayer::mesh_uv`), so where nothing is painted
//!   it looks as it does without paint.
//!
//! The mesh's key depends only on the geometry, so painting a stroke sends
//! only new weights. A part with no paint, no layers, or one that's see-
//! through or animated is drawn as before.

use std::hash::{DefaultHasher, Hash, Hasher};
use std::sync::Arc;

use axcenity_assets::Assets;
use axcenity_core::surface_paint::{DEFAULT_DETAIL, Face, MAX_PAINT_LAYERS, PaintMask};
use axcenity_core::{ClassName, Instance, InstanceId, Value, World};
use axcenity_render::glam::{Mat3, Mat4, Vec2, Vec3};
use axcenity_render::{
    DrawItem, Material, MeshSource, Shape, TerrainLayer, TerrainLayers, TerrainSurface,
    TerrainView, TextureSource,
};

use axcenity_procedural::paint_frame;

/// The most texels a painted item's weights hold (a side 1,024 square):
/// a part bigger than this at its `Detail` is drawn coarser.
pub(crate) const MOST_TEXELS: usize = 1 << 20;

/// The widest a weights atlas is.
const MOST_SIDE: u32 = 4096;

/// What a part's SurfacePaint paints with, read once per part.
struct Paint<'a> {
    mask: PaintMask,
    layers: Vec<&'a Instance>,
    /// Changes with the mask, so new weights are sent only then.
    mask_key: u64,
}

/// The SurfacePaint `part` paints with, if it's on and has layers and
/// paint: its first enabled SurfacePaint child.
fn paint_of<'a>(world: &'a World, part: &Instance) -> Option<Paint<'a>> {
    let paint = part.children().iter().find_map(|&child| {
        let child = world.get(child)?;
        (child.class() == ClassName::SurfacePaint
            && child.property("Enabled").and_then(Value::as_bool) != Some(false))
        .then_some(child)
    })?;
    let layers: Vec<&Instance> = paint
        .children()
        .iter()
        .filter_map(|&id| world.get(id))
        .filter(|child| child.class() == ClassName::PaintLayer)
        .take(MAX_PAINT_LAYERS)
        .collect();
    if layers.is_empty() {
        return None;
    }
    let data = paint.property("Data").and_then(Value::as_str).unwrap_or("");
    let detail = paint
        .property("Detail")
        .and_then(Value::as_number)
        .unwrap_or(axcenity_core::surface_paint::DEFAULT_DETAIL as f64) as f32;
    let mask = PaintMask::decode(data, detail)?;
    if mask.is_empty() {
        return None;
    }
    let mut hasher = DefaultHasher::new();
    data.hash(&mut hasher);
    detail.to_bits().hash(&mut hasher);
    Some(Paint {
        mask,
        layers,
        mask_key: hasher.finish(),
    })
}

/// The instances what a part's paint is read from, for the retained draw
/// cache: its SurfacePaints and their PaintLayers.
pub(crate) fn paint_dependencies(world: &World, part: &Instance, found: &mut Vec<InstanceId>) {
    let wall = part
        .parent()
        .and_then(|parent| world.get(parent))
        .filter(|parent| parent.class() == ClassName::PlanWall);
    let walls = wall.map(Instance::children).unwrap_or_default();
    // Its rooms' paint lies under it.
    if let Some(plan) = wall
        .and_then(|wall| wall.parent())
        .and_then(|plan| world.get(plan))
    {
        found.extend(plan.children().iter().copied().filter(|&room| {
            world
                .get(room)
                .is_some_and(|room| room.class() == ClassName::PlanRoom)
        }));
    }
    for &child in part.children().iter().chain(walls) {
        let Some(instance) = world.get(child) else {
            continue;
        };
        if instance.class() != ClassName::SurfacePaint {
            continue;
        }
        found.push(child);
        found.extend(instance.children().iter().copied().filter(|&layer| {
            world
                .get(layer)
                .is_some_and(|layer| layer.class() == ClassName::PaintLayer)
        }));
    }
}

/// The floor plan wall `id` is a piece of, if it is one.
fn generator_wall(world: &World, id: InstanceId) -> Option<InstanceId> {
    let parent = world.get(id)?.parent()?;
    (world.get(parent)?.class() == ClassName::PlanWall
        && axcenity_core::spline::is_generated(world, id))
    .then_some(parent)
}

/// A room's wall paint as a layer: Plastic in its colour, as a plain wall.
fn color_layer(color: axcenity_core::Color3, index: usize) -> TerrainLayer {
    let preset = axcenity_core::Material::Plastic.preset();
    let mut out = own_layer(&Material {
        base_color: [color.r, color.g, color.b],
        metalness: preset.metalness as f32,
        roughness: preset.roughness as f32,
        ..Material::default()
    });
    out.mesh_uv = false;
    out.triplanar = true;
    out.tile_size = 8.0;
    out.debug_color = DEBUG_COLORS[index % DEBUG_COLORS.len()];
    out
}

/// Makes the items the part `id` just drew, `items[first..]`, painted
/// ones, if it has paint (or is a piece of a painted floor plan wall). See
/// the module docs. Returns its layers' built-in materials, for its
/// Weathering (`aging.rs`): `None` for its own look, first.
pub(crate) fn paint_part(
    world: &World,
    assets: &Assets,
    id: InstanceId,
    items: &mut [DrawItem],
) -> Option<Vec<Option<axcenity_core::Material>>> {
    if items.is_empty() {
        return None;
    }
    // A floor plan wall's pieces share the wall's paint, in its frame, and
    // its rooms' paint lies under it.
    let wall = generator_wall(world, id);
    let owner = paint_frame::paint_owner(world, id).or(wall)?;
    let brushed = world.get(owner).and_then(|owner| paint_of(world, owner));
    let fills = if Some(owner) == wall {
        paint_frame::room_fills(world, owner)
    } else {
        Vec::new()
    };
    if brushed.is_none() && fills.is_empty() {
        return None;
    }
    let frame = paint_frame::frame_of(world, owner)?.matrix();
    let detail = brushed
        .as_ref()
        .map_or(DEFAULT_DETAIL, |paint| paint.mask.detail());
    let brush_layers = brushed.as_ref().map_or(0, |paint| paint.layers.len());
    let (rooms, colors) = paint_frame::room_mask(&fills, detail, MAX_PAINT_LAYERS - brush_layers);
    let mut hasher = DefaultHasher::new();
    format!("{fills:?}").hash(&mut hasher);
    let (mask, layers) = match &brushed {
        Some(paint) => {
            paint.mask_key.hash(&mut hasher);
            (
                paint.mask.over(&rooms, colors.len()),
                paint.layers.as_slice(),
            )
        }
        None => (rooms, &[][..]),
    };
    if mask.is_empty() {
        return None;
    }
    let paint = Paint {
        mask,
        layers: layers.to_vec(),
        mask_key: hasher.finish(),
    };
    let painted: Vec<TerrainLayer> = colors
        .iter()
        .enumerate()
        .map(|(index, &color)| color_layer(color, index + 1))
        .chain(
            paint
                .layers
                .iter()
                .enumerate()
                .map(|(index, layer)| paint_layer(layer, assets, colors.len() + index + 1)),
        )
        .collect();
    for (index, item) in items.iter_mut().enumerate() {
        if item.material.opacity < 1.0
            || item.skin.is_some()
            || item.material.water.is_some()
            || item.material.terrain.is_some()
        {
            continue;
        }
        let Some(source) = corners_of(&item.shape) else {
            continue;
        };
        let Some(mesh) = painted_mesh(&source, item, frame, &paint.mask, (id, index)) else {
            continue;
        };
        let weights = mesh.weights(&paint.mask, paint.mask_key);
        let mut layers = vec![own_layer(&item.material)];
        layers.extend(painted.iter().cloned());
        let layers = Arc::new(surface_layers((id, index), layers));
        item.shape = Shape::Mesh(Arc::new(mesh.source));
        item.transform = frame;
        item.uv_tile = 0.0;
        item.sway = None;
        item.material = Material {
            terrain: Some(TerrainSurface {
                layers,
                weights,
                ground: None,
            }),
            ..Material::default()
        };
    }
    let mut kinds = vec![None];
    kinds.extend(
        colors
            .iter()
            .map(|_| Some(axcenity_core::Material::Plastic)),
    );
    kinds.extend(paint.layers.iter().map(|layer| {
        Some(
            layer
                .property("Material")
                .and_then(Value::as_material)
                .unwrap_or(axcenity_core::Material::Brick),
        )
    }));
    Some(kinds)
}

/// A mesh's corners as painting reads them.
struct Corners {
    positions: Vec<[f32; 3]>,
    normals: Vec<[f32; 3]>,
    uvs: Vec<[f32; 2]>,
    tangents: Vec<[f32; 4]>,
    indices: Vec<u32>,
    /// The same for the same mesh.
    key: u64,
}

fn corners_of(shape: &Shape) -> Option<Corners> {
    match shape {
        Shape::Mesh(source) => Some(Corners {
            positions: source.positions().to_vec(),
            normals: source.normals().to_vec(),
            uvs: source.uvs().to_vec(),
            tangents: source.tangents().to_vec(),
            indices: source.indices().to_vec(),
            key: source.key(),
        }),
        built_in => {
            let mesh = axcenity_render::built_in_mesh(built_in)?;
            let key = match built_in {
                Shape::Block => 1,
                Shape::Sphere => 2,
                Shape::Cylinder => 3,
                Shape::Wedge => 4,
                _ => 5,
            };
            Some(Corners {
                positions: mesh.vertices.iter().map(|v| v.position).collect(),
                normals: mesh.vertices.iter().map(|v| v.normal).collect(),
                uvs: mesh.vertices.iter().map(|v| v.uv).collect(),
                tangents: mesh.vertices.iter().map(|v| v.tangent).collect(),
                indices: mesh.indices.iter().map(|&i| u32::from(i)).collect(),
                key,
            })
        }
    }
}

/// A painted item's mesh before its weights are filled in.
struct Painted {
    source: PaintedMesh,
    /// Each side's stretch of the mask, where it is in the atlas.
    rects: Vec<Rect>,
    atlas: (u32, u32),
    /// Texels a unit in the atlas (the mask's, or coarser for a big part).
    detail: f32,
    /// Which painted item it is, for the weights' key.
    id: u64,
}

/// One side's stretch of the mask in the atlas: texels `x0..x0 + width`
/// and `y0..y0 + height` of the side's grid (at the atlas's detail), at
/// (`at_x`, `at_y`) in the atlas with a texel of edge round it.
#[derive(Clone, Copy, Debug)]
struct Rect {
    face: Face,
    /// Its slice (a model's, `PaintMask::slice_of`; 0 for a part's).
    z: i32,
    x0: i32,
    y0: i32,
    width: u32,
    height: u32,
    at_x: u32,
    at_y: u32,
}

/// Makes the painted mesh for `item` of a part in `frame`: see the module
/// docs. `None` for a mesh with nothing to draw.
fn painted_mesh(
    source: &Corners,
    item: &DrawItem,
    frame: Mat4,
    mask: &PaintMask,
    which: (InstanceId, usize),
) -> Option<Painted> {
    if source.indices.len() < 3 || source.positions.is_empty() {
        return None;
    }
    let to_frame = frame.inverse() * item.transform;
    let normal_matrix = Mat3::from_mat4(to_frame).inverse().transpose();
    let positions: Vec<Vec3> = source
        .positions
        .iter()
        .map(|&p| to_frame.transform_point3(Vec3::from(p)))
        .collect();
    let normals: Vec<Vec3> = source
        .normals
        .iter()
        .map(|&n| (normal_matrix * Vec3::from(n)).normalize_or(Vec3::Y))
        .collect();
    let own_uvs = own_uvs(source, item);
    // A transform that mirrors turns the triangles inside out.
    let flipped = Mat3::from_mat4(to_frame).determinant() < 0.0;

    // Each triangle's side, and its corners on that side.
    // A model's surfaces read the slice of the mask they lie in.
    let mut corner_of: rustc_hash::FxHashMap<(u32, Face, i32), u32> = Default::default();
    let mut out = PaintedMesh::default();
    let mut faces_of_corners: Vec<(Face, i32)> = Vec::new();
    for triangle in source.indices.chunks_exact(3) {
        let [a, b, c] = [triangle[0], triangle[1], triangle[2]];
        let Some((&pa, &pb, &pc)) = positions
            .get(a as usize)
            .zip(positions.get(b as usize))
            .zip(positions.get(c as usize))
            .map(|((pa, pb), pc)| (pa, pb, pc))
        else {
            continue;
        };
        let mut facing = (pb - pa).cross(pc - pa);
        if flipped {
            facing = -facing;
        }
        if facing.length_squared() <= 1e-20 {
            continue;
        }
        let face = Face::facing(facing.normalize().to_array());
        let z = mask.slice_of(face, ((pa + pb + pc) / 3.0).to_array());
        let corners = if flipped { [a, c, b] } else { [a, b, c] };
        for corner in corners {
            let index = *corner_of.entry((corner, face, z)).or_insert_with(|| {
                let at = corner as usize;
                out.positions.push(positions[at].to_array());
                out.normals
                    .push(normals.get(at).copied().unwrap_or(Vec3::Y).to_array());
                let own = own_uvs.get(at).copied().unwrap_or_default();
                out.tangents.push([own.x, own.y, 0.0, 1.0]);
                faces_of_corners.push((face, z));
                (out.positions.len() - 1) as u32
            });
            out.indices.push(index);
        }
    }
    if out.indices.is_empty() {
        return None;
    }

    // Each side's stretch, at the mask's detail or coarser for a big part.
    let mut extents: Vec<((Face, i32), Vec2, Vec2)> = Vec::new();
    for (corner, &side) in faces_of_corners.iter().enumerate() {
        let [u, v] = side.0.coords(out.positions[corner]);
        let at = Vec2::new(u, v);
        match extents.iter_mut().find(|(f, _, _)| *f == side) {
            Some((_, low, high)) => {
                *low = low.min(at);
                *high = high.max(at);
            }
            None => extents.push((side, at, at)),
        }
    }
    let rect_at = |detail: f32, low: Vec2, high: Vec2| {
        let x0 = (low.x * detail).floor() as i32;
        let y0 = (low.y * detail).floor() as i32;
        let x1 = ((high.x * detail).ceil() as i32).max(x0 + 1);
        let y1 = ((high.y * detail).ceil() as i32).max(y0 + 1);
        (x0, y0, (x1 - x0) as u32, (y1 - y0) as u32)
    };
    let area = |detail: f32| -> usize {
        extents
            .iter()
            .map(|&(_, low, high)| {
                let (_, _, w, h) = rect_at(detail, low, high);
                (w as usize + 2) * (h as usize + 2)
            })
            .sum()
    };
    let mut detail = mask.detail();
    while area(detail) > MOST_TEXELS && detail > 0.05 {
        detail *= (MOST_TEXELS as f32 / area(detail) as f32).sqrt().min(0.95);
    }
    let mut rects: Vec<Rect> = extents
        .iter()
        .map(|&((face, z), low, high)| {
            let (x0, y0, width, height) = rect_at(detail, low, high);
            Rect {
                face,
                z,
                x0,
                y0,
                width,
                height,
                at_x: 0,
                at_y: 0,
            }
        })
        .collect();
    let atlas = pack(&mut rects)?;

    // Each corner's place in the atlas.
    out.uvs = faces_of_corners
        .iter()
        .enumerate()
        .map(|(corner, &(face, z))| {
            let rect = rects
                .iter()
                .find(|r| r.face == face && r.z == z)
                .expect("every side has a rect");
            let [u, v] = face.coords(out.positions[corner]);
            [
                (rect.at_x as f32 + 1.0 + (u * detail - rect.x0 as f32)) / atlas.0 as f32,
                (rect.at_y as f32 + 1.0 + (v * detail - rect.y0 as f32)) / atlas.1 as f32,
            ]
        })
        .collect();
    let mut hasher = DefaultHasher::new();
    ("painted part", which.0, which.1).hash(&mut hasher);
    let id = hasher.finish();
    // The geometry, not the paint: a stroke keeps the mesh.
    source.key.hash(&mut hasher);
    for column in to_frame.to_cols_array() {
        column.to_bits().hash(&mut hasher);
    }
    detail.to_bits().hash(&mut hasher);
    // A model's first paint slices its mask, which splits its sides.
    mask.is_sliced().hash(&mut hasher);
    for uv in &own_uvs {
        uv.x.to_bits().hash(&mut hasher);
        uv.y.to_bits().hash(&mut hasher);
    }
    // Bit 62 set and 63 clear, as terrain chunks are, so it never matches
    // a model's or a posed model's key.
    out.key = (hasher.finish() & !(1 << 63)) | 1 << 62;
    Some(Painted {
        source: out,
        rects,
        atlas,
        detail,
        id,
    })
}

/// Lays `rects` (each with a texel of edge round it) out in rows, tallest
/// first, and returns the atlas's size. `None` past [`MOST_SIDE`].
fn pack(rects: &mut [Rect]) -> Option<(u32, u32)> {
    let total: u64 = rects
        .iter()
        .map(|r| u64::from(r.width + 2) * u64::from(r.height + 2))
        .sum();
    let widest = rects.iter().map(|r| r.width + 2).max().unwrap_or(1);
    let width = widest
        .max((total as f64).sqrt().ceil() as u32)
        .min(MOST_SIDE);
    if widest > width {
        return None;
    }
    let mut order: Vec<usize> = (0..rects.len()).collect();
    order.sort_by_key(|&i| std::cmp::Reverse(rects[i].height));
    let (mut x, mut y, mut row) = (0u32, 0u32, 0u32);
    for i in order {
        let (w, h) = (rects[i].width + 2, rects[i].height + 2);
        if x + w > width {
            x = 0;
            y += row;
            row = 0;
        }
        rects[i].at_x = x;
        rects[i].at_y = y;
        x += w;
        row = row.max(h);
    }
    let height = y + row;
    (height <= MOST_SIDE).then_some((width, height.max(1)))
}

impl Painted {
    /// The two weight textures: the part's own look and layers 1 to 3,
    /// then layers 4 to 7, as `TerrainSurface::weights` wants them.
    fn weights(&self, mask: &PaintMask, mask_key: u64) -> [Arc<dyn TextureSource>; 2] {
        let (width, height) = self.atlas;
        let mut low = vec![0u8; (width * height * 4) as usize];
        let mut high = vec![0u8; (width * height * 4) as usize];
        // Unused atlas texels are the part's own look.
        for texel in low.chunks_exact_mut(4) {
            texel[0] = 255;
        }
        let scale = mask.detail() / self.detail;
        for rect in &self.rects {
            for j in -1..=rect.height as i32 {
                for i in -1..=rect.width as i32 {
                    // The edge repeats the rect's own outer texels.
                    let ci = i.clamp(0, rect.width as i32 - 1);
                    let cj = j.clamp(0, rect.height as i32 - 1);
                    let (mx, my) = if scale == 1.0 {
                        (rect.x0 + ci, rect.y0 + cj)
                    } else {
                        (
                            (((rect.x0 + ci) as f32 + 0.5) * scale).floor() as i32,
                            (((rect.y0 + cj) as f32 + 0.5) * scale).floor() as i32,
                        )
                    };
                    let weights = mask.texel_in(rect.face, mx, my, rect.z);
                    let painted: u32 = weights.iter().map(|&w| u32::from(w)).sum();
                    let x = (rect.at_x as i32 + 1 + i) as u32;
                    let y = (rect.at_y as i32 + 1 + j) as u32;
                    let at = ((y * width + x) * 4) as usize;
                    low[at] = 255u32.saturating_sub(painted) as u8;
                    low[at + 1..at + 4].copy_from_slice(&weights[0..3]);
                    high[at..at + 4].copy_from_slice(&weights[3..7]);
                }
            }
        }
        let key = |half: u8| {
            let mut hasher = DefaultHasher::new();
            ("painted weights", self.id, self.source.key, mask_key, half).hash(&mut hasher);
            hasher.finish()
        };
        [
            Arc::new(Weights {
                key: key(0),
                size: self.atlas,
                rgba: low,
            }),
            Arc::new(Weights {
                key: key(1),
                size: self.atlas,
                rgba: high,
            }),
        ]
    }
}

/// Each corner's texture coordinates as the item shader would place them
/// for `item`: tiled by its `uv_tile` along the part's edges, then by its
/// material's scale, turn and offset (`shader.wgsl`'s `vs_main`).
fn own_uvs(source: &Corners, item: &DrawItem) -> Vec<Vec2> {
    let material = &item.material;
    let [su, sv] = material.uv_scale;
    let (sin, cos) = material.uv_rotation.sin_cos();
    let column_u = Vec2::new(cos * su, -sin * su);
    let column_v = Vec2::new(sin * sv, cos * sv);
    let offset = Vec2::from(material.uv_offset);
    (0..source.positions.len())
        .map(|i| {
            let mut uv = Vec2::from(source.uvs.get(i).copied().unwrap_or_default());
            if item.uv_tile > 0.0
                && let (Some(&tangent), Some(&normal)) =
                    (source.tangents.get(i), source.normals.get(i))
            {
                let t = Vec3::new(tangent[0], tangent[1], tangent[2]);
                let v_dir = Vec3::from(normal).cross(t) * tangent[3];
                let along_u = item.transform.transform_vector3(t).length();
                let along_v = item.transform.transform_vector3(v_dir).length();
                uv *= Vec2::new(along_u, along_v) / item.uv_tile;
            }
            column_u * uv.x + column_v * uv.y + offset
        })
        .collect()
}

/// The part's own look as the first layer, read at its own texture
/// coordinates.
fn own_layer(material: &Material) -> TerrainLayer {
    let maps = &material.maps;
    TerrainLayer {
        color: material.base_color,
        base_color_texture: material.base_color_texture.clone(),
        normal: maps.normal.clone(),
        metalness_map: maps.metalness.clone(),
        roughness_map: maps.roughness.clone(),
        occlusion: maps.occlusion.clone(),
        height: maps.height.clone(),
        metalness: material.metalness,
        roughness: material.roughness,
        tile_size: 1.0,
        rotation_degrees: 0.0,
        triplanar: false,
        anti_tiling: 0.0,
        macro_variation: 0.0,
        shore_wetness: 0.0,
        submerged_color: [1.0; 3],
        height_blend: 0.5,
        parallax_depth: 0.0,
        ripples: axcenity_render::Ripples::OFF,
        debug_color: DEBUG_COLORS[0],
        mesh_uv: true,
    }
}

/// A PaintLayer as the renderer takes it: its material file, else its
/// texture maps, else its built-in Material's look, tinted by its Color
/// and placed on each side of the part (triplanar in its frame).
fn paint_layer(layer: &Instance, assets: &Assets, index: usize) -> TerrainLayer {
    let number = |name, default: f32| {
        layer
            .property(name)
            .and_then(Value::as_number)
            .map_or(default, |n| n as f32)
    };
    let tint = layer
        .property("Color")
        .and_then(Value::as_color3)
        .map_or([1.0; 3], |c| [c.r, c.g, c.b]);
    let has_maps = layer
        .property("ColorMap")
        .and_then(Value::as_str)
        .is_some_and(|path| !path.is_empty());
    let mut out = if let Some(standard) = crate::material::variant_of(layer, assets) {
        let material = crate::material::variant_material(&standard, assets);
        let mut out = own_layer(&material);
        out.color = std::array::from_fn(|i| material.base_color[i] * tint[i]);
        out
    } else if has_maps {
        crate::terrain::terrain_layer(layer, assets, index)
    } else {
        let kind = layer
            .property("Material")
            .and_then(Value::as_material)
            .unwrap_or(axcenity_core::Material::Brick);
        let preset = kind.preset();
        let mut material = Material {
            base_color: tint,
            metalness: preset.metalness as f32,
            roughness: preset.roughness as f32,
            ..Material::default()
        };
        if let Some(surface) = crate::surfaces::of(kind) {
            surface.apply(&mut material);
        }
        own_layer(&material)
    };
    out.mesh_uv = false;
    out.triplanar = true;
    out.tile_size = number("TileSize", 8.0).max(0.05);
    out.rotation_degrees = number("TextureRotation", 0.0);
    out.anti_tiling = number("AntiTiling", 0.5).clamp(0.0, 1.0);
    out.height_blend = number("HeightBlend", 0.5).clamp(0.0, 1.0);
    out.macro_variation = 0.0;
    out.parallax_depth = 0.0;
    out.debug_color = DEBUG_COLORS[index % DEBUG_COLORS.len()];
    out
}

/// Each layer's colour in the terrain's Weights view.
const DEBUG_COLORS: [[f32; 3]; 8] = [
    [0.6, 0.6, 0.6],
    [0.9, 0.3, 0.2],
    [0.3, 0.8, 0.3],
    [0.25, 0.45, 0.95],
    [0.95, 0.85, 0.2],
    [0.8, 0.35, 0.85],
    [0.2, 0.85, 0.85],
    [0.95, 0.6, 0.25],
];

/// The layers of painted item `which`, keyed by everything in them.
fn surface_layers(which: (InstanceId, usize), layers: Vec<TerrainLayer>) -> TerrainLayers {
    let mut id = DefaultHasher::new();
    ("painted layers", which.0, which.1).hash(&mut id);
    let mut key = DefaultHasher::new();
    for layer in &layers {
        format!(
            "{:?} {:?} {} {} {} {} {} {} {} {}",
            layer.color,
            layer.debug_color,
            layer.metalness,
            layer.roughness,
            layer.tile_size,
            layer.rotation_degrees,
            layer.anti_tiling,
            layer.height_blend,
            layer.triplanar,
            layer.mesh_uv
        )
        .hash(&mut key);
        [
            layer.base_color_texture.as_ref().map(|t| t.key()),
            layer.normal.as_ref().map(|m| m.texture.key()),
            layer.roughness_map.as_ref().map(|m| m.texture.key()),
            layer.metalness_map.as_ref().map(|m| m.texture.key()),
            layer.occlusion.as_ref().map(|m| m.texture.key()),
            layer.height.as_ref().map(|m| m.texture.key()),
        ]
        .hash(&mut key);
        layer
            .normal
            .as_ref()
            .map(|m| m.scale.to_bits())
            .hash(&mut key);
    }
    TerrainLayers {
        id: id.finish(),
        key: key.finish(),
        layers,
        view: TerrainView::Shaded,
        height_range: [0.0, 1.0],
        grid_origin: [0.0, 0.0],
        grid_cell: [1.0, 1.0],
        on_mesh: true,
        aging: Vec::new(),
        shore: None,
    }
}

/// A painted item's mesh, handed to the renderer.
#[derive(Default)]
struct PaintedMesh {
    key: u64,
    positions: Vec<[f32; 3]>,
    normals: Vec<[f32; 3]>,
    /// Into the weights atlas.
    uvs: Vec<[f32; 2]>,
    /// `xy`: the part's own texture coordinates.
    tangents: Vec<[f32; 4]>,
    indices: Vec<u32>,
}

impl MeshSource for PaintedMesh {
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
}

struct Weights {
    key: u64,
    size: (u32, u32),
    rgba: Vec<u8>,
}

impl TextureSource for Weights {
    fn key(&self) -> u64 {
        self.key
    }
    fn size(&self) -> (u32, u32) {
        self.size
    }
    fn rgba(&self) -> &[u8] {
        &self.rgba
    }
}

#[cfg(test)]
#[path = "surface_paint_tests.rs"]
mod tests;
