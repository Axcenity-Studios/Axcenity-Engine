# Surface paint

Materials painted onto parts in the scene (Paul's request of 2026-12-23: blend brick, plaster, moss and the like onto walls and models without opening Model Studio). A `SurfacePaint` inside a part holds up to 7 `PaintLayer`s; each is blended over the part's own look wherever it's painted, with soft edges. `core` keeps the paint, `scene` turns a painted part into a layered draw item, and `render` draws it with the terrain pipeline. Stage 1 is the classes, the saved paint, drawing and the script API; stage 2 the Scene view's Paint Surfaces brush ([editor/building.md](../editor/building.md)); floor plan walls and models come next.

## The classes

- `SurfacePaint`: `Enabled` (true; false shows the part's own look and keeps the paint), `Detail` (texels per unit, 16 by default, 2 to 64, `core::surface_paint::DETAIL_RANGE`) and `Data` (the paint, as text). The first enabled one inside a part is drawn.
- `PaintLayer`, inside a SurfacePaint: the first is layer 1, the next layer 2 and so on; layer 0 is the part's own look. Its look is, in order of preference, a material file (`MaterialVariant`), its own maps (`ColorMap`, `NormalMap`, `RoughnessMap`, `MetalnessMap`, `AmbientOcclusionMap`, `HeightMap` with the TerrainLayer's channel settings) or the built-in `Material` (Brick by default, `surfaces::of(kind)` with the preset's metalness and roughness), tinted by `Color`. `TileSize` (8, as a part's brick), `TextureRotation`, `AntiTiling` and `HeightBlend` are the terrain layer's.

## The paint (`core/src/surface_paint.rs`)

The paint isn't stored on the mesh's corners: a plain wall has four, so they couldn't hold a soft edge. It's a `PaintMask` in units on a box projection in the part's own frame (its `Position` and `Orientation`, no scale): six sides (`Face`, PosX to NegZ), each a grid of `Detail` texels per unit, kept as sparse 16 × 16 tiles (`TILE`) that only exist where something is painted. A texel holds one weight (0 to 255) per painted layer; what's left is the part's own look. So resizing a part doesn't stretch the paint (it stays in units from its middle), and a wall gets the same detail whatever its corners.

`Face::coords` places a point on a side's grid: the X sides use (Z, Y), the Y sides (X, Z), the Z sides (X, Y).

- `dab(&Dab, bounds)`: one stroke of the brush round `center` (in the part's frame), with `radius`, `strength`, `hardness` (the soft edge) and a `layer` (0 paints the own look back, which is how erasing works). With the part's box as `bounds`, texels within the radius in 3D are painted on every side facing the dab or next to it (facing > -0.1), so paint goes round an edge but never through to the back of a wall. Without bounds (a model), only sides the surface faces (> 0.3) are painted, less where the surface is at an angle, so two sides blend across a curve. A texel moves toward its target by the strength and rounds toward it, so many light dabs still get there.
- `fill(face, min, max, layer, amount, erase)`, `clear(layer)` (0 for all), `remove_layer(layer)` (when a PaintLayer is deleted, the ones after it move down), `with_detail` (resamples), `shares_at(point, normal)`.
- `encode` / `decode`: `SP1:` and base64 of a run-length packing of the detail, the tile count and each tile's face, x, y and weights layer by layer. Empty tiles aren't kept.

## Drawing (`scene/src/surface_paint.rs`, `terrain.wgsl`)

`draw_list.rs`'s `add_instance` hands a base part's new items to `paint_part`. A part with an enabled SurfacePaint, at least one PaintLayer and paint in it has each solid item (not see-through, skinned, water or terrain) remade:

- Its mesh (the MeshPart's model, or `render::built_in_mesh` for a Block, Sphere, Cylinder, Wedge or CornerWedge) is rebuilt at the part's size in its frame. Each triangle takes the side its normal faces most, its corners are split per side, and each side's used rectangle (plus a 1-texel gutter) is shelf-packed into one atlas (`pack`, at most 4096 across). A huge part's detail is lowered until the atlas is at most 2²⁰ texels (`MOST_TEXELS`), so it's coarser but keeps its paint.
- Its UVs point into that atlas, and its own UVs (as the item shader tiles them: `uv_tile` and the material's scale, turn and offset, `own_uvs`) go in the tangent's xy.
- Its material becomes `Material::terrain`: `TerrainLayers` with `on_mesh` set, layer 0 the part's own look (`TerrainLayer::mesh_uv`, read at its own UVs), then the PaintLayers (triplanar), and two weight textures (low = own look and layers 1–3, high = layers 4–7) made from the mask with clamped gutters.

The mesh's key hashes only its geometry, so a stroke sends new weight textures and keeps the mesh. The retained draw cache lists a part's SurfacePaints and PaintLayers among its dependencies (`paint_dependencies`).

In `terrain.wgsl`, `Terrain::place.x` = 1 (`on_mesh`) places the layers in the mesh's own space instead of the world's: triplanar on `local_position` with the model's unit axes turning the normal back, so the paint turns with the part, and no snow lift. A layer with `variation.z` = 1 (`mesh_uv`) samples at the corner UVs from the tangent with a cotangent frame from their derivatives (V runs down).

## Scripts

`SurfacePaint:PaintAt(position, radius, layer, strength?)` (a world position; the layer is a PaintLayer or its number, 0 for the own look; it paints the side of the part's box nearest the point with the box as bounds, hardness 0.5), `Fill(layer, amount?)`, `Clear(layer?)` and `GetPaintAt(position, layer)`. Each writes `Data`, so paint is saved and sent like any property (`script/src/surface_paint.rs`).

## Limits

- A MeshPart's surfaces at different depths that face the same way share paint (the box projection has one grid per side).
- Atlas mipmaps can bleed across rectangles far away.
- A painted item doesn't glow (the terrain pipeline has no emission).
- Layers whose textures match but whose tints differ are kept as separate arrays.
