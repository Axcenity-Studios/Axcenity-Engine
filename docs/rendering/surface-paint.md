# Surface paint

Materials painted onto parts in the scene (Paul's request of 2026-12-23: blend brick, plaster, moss and the like onto walls and models without opening Model Studio). A `SurfacePaint` inside a part holds up to 7 `PaintLayer`s; each is blended over the part's own look wherever it's painted, with soft edges. `core` keeps the paint, `scene` turns a painted part into a layered draw item, and `render` draws it with the terrain pipeline. Stage 1 is the classes, the saved paint, drawing and the script API; stage 2 the Scene view's Paint Surfaces brush ([editor/building.md](../editor/building.md)); stage 3 floor plan walls (below); stage 4 Weathering on painted layers and sliced paint on models.

## The classes

- `SurfacePaint`: `Enabled` (true; false shows the part's own look and keeps the paint), `Detail` (texels per unit, 16 by default, 2 to 64, `core::surface_paint::DETAIL_RANGE`) and `Data` (the paint, as text). The first enabled one inside a part is drawn.
- `PaintLayer`, inside a SurfacePaint: the first is layer 1, the next layer 2 and so on; layer 0 is the part's own look. Its look is, in order of preference, a material file (`MaterialVariant`), its own maps (`ColorMap`, `NormalMap`, `RoughnessMap`, `MetalnessMap`, `AmbientOcclusionMap`, `HeightMap` with the TerrainLayer's channel settings) or the built-in `Material` (Brick by default, `surfaces::of(kind)` with the preset's metalness and roughness), tinted by `Color`. `TileSize` (8, as a part's brick), `TextureRotation`, `AntiTiling` and `HeightBlend` are the terrain layer's.

## The paint (`core/src/surface_paint.rs`)

The paint isn't stored on the mesh's corners: a plain wall has four, so they couldn't hold a soft edge. It's a `PaintMask` in units on a box projection in the part's own frame (its `Position` and `Orientation`, no scale): six sides (`Face`, PosX to NegZ), each a grid of `Detail` texels per unit, kept as sparse 16 × 16 tiles (`TILE`) that only exist where something is painted. A texel holds one weight (0 to 255) per painted layer; what's left is the part's own look. So resizing a part doesn't stretch the paint (it stays in units from its middle), and a wall gets the same detail whatever its corners.

`Face::coords` places a point on a side's grid: the X sides use (Z, Y), the Y sides (X, Z), the Z sides (X, Y).

A model's surfaces aren't all on its box, so its mask is **sliced**: a MeshPart's first brush dab (painted without bounds) gives it slices `MODEL_SLICE` (0.5 units) deep along each side's axis, each with its own grid (`TileKey::z`, `slice_of`). A dab paints every slice its ball reaches, a surface reads the slice it lies in (scene gives each triangle the slice of its middle, and a rectangle in the atlas per side and slice), and `fill_all` fills every slice through the box. A sliced mask is saved as `SP2:` (its slice depth after the detail, each tile's slice after its place); `SP1:` masks keep one grid a side, and a mask painted before slices keeps it.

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

## Floor plan walls (`procedural/src/paint_frame.rs`)

A SurfacePaint can sit in a `PlanWall` as well as a part. Where paint lies is a `PaintFrame` (`frame_of`): a part's own frame and `Size`, or a wall's frame, X along it from its middle, Y up from the middle of its height (from under the floor, `-FloorThickness`, to its top), Z across it, its box reaching a thickness past each end over the mitred corners. Every piece the wall is made of (round its doors and windows) is drawn in that frame, so they share one paint (`paint_owner`: the piece's own SurfacePaint, else its wall's).

- **It stays.** A generator's children are what it made, except a SurfacePaint (`core::spline::kept_in_generator`): `made_children` are compared, destroyed and remade by `Generators::update` and left out of Bake and of collaboration's hosted world; `kept_children` are saved (`project` world files, `save` snapshots) and shown in the Explorer. The plan's signature reads its items' own properties, not their children's, so a stroke doesn't remake the wall.
- **A room's paint is the lowest layer.** A PlanRoom's `PaintWalls` and `WallPaint` are no longer 0.04-deep strips: `room_fills` finds the faces round each painted room (`floor_plan::room_paint`, the same faces its baseboards follow) that lie along the wall and covers that side of its box, from the floor to the ceiling, in the wall's frame. `scene` draws them as Plastic layers (matte, as plain walls) in the room's colour (`room_mask`, one layer per colour) under the wall's own SurfacePaint (`PaintMask::over` moves its layers up and lets the room's paint show where it shows its own look). They follow the rooms as the plan changes, and a wall's pieces list the plan's rooms among their draw dependencies.
- **Bake as Meshes** merges painted pieces too: `merge_paint` gives the merged MeshPart one SurfacePaint with each look once (by every property but the name; at most 7, `paint_looks` lets the editor split a batch that would have more) and lays each piece's texels, several samples apiece, onto the model's sliced mask where its sides now are (`PaintMask::put`, keeping each layer's larger weight). Test: `a_mesh_merged_from_painted_parts_keeps_each_ones_paint_where_it_was`.
- **Brush and scripts.** Selecting a wall selects the PlanWall, so the brush paints it as one (`spot` maps a hit on a piece to its wall); `PaintAt` and the rest work in its frame.
- **Bake** (`app/floor_plans.rs` `bake_level`) moves only what each item made and gives each piece of a painted wall a SurfacePaint of its own (`carry`): a "Wall Paint" layer per room colour, then copies of the wall's layers, with the mask resampled into the piece's frame (`PaintMask::resampled`). Tests: `procedural/src/paint_frame_tests.rs`, `floor_plan_finish_tests.rs`, scene `a_room_s_wall_paint_and_a_wall_s_brushed_paint_draw_on_its_pieces`, editor `a_floor_plan_wall_is_painted_as_one_and_keeps_its_paint`, project `a_floor_plan_walls_paint_is_saved_and_what_it_made_isnt`.

## Scripts

`SurfacePaint:PaintAt(position, radius, layer, strength?)` (a world position; the layer is a PaintLayer or its number, 0 for the own look; it paints the side of the part's (or floor plan wall's) box nearest the point with the box as bounds, hardness 0.5), `Fill(layer, amount?)`, `Clear(layer?)` and `GetPaintAt(position, layer)`. Each writes `Data`, so paint is saved and sent like any property (`script/src/surface_paint.rs`).

## Sample and guide

The `surface-paint` sample (`crates/samples/projects/surface-paint`) has a free-standing wall with brick and moss painted on its plaster, a floor plan house with moss along its front wall's foot and a room's Paint Walls inside, under a Weathering. Its `moss.server.lua` grows the wall's moss a dab a second with `PaintAt`. The paint in `world.json` was made with `PaintMask::dab` (irregular patches of small dabs). Player test: `the_surface_paint_example_grows_moss_along_the_wall` (`player/src/tool_tests.rs`). The Learn page is `documentation/learn/materials-and-textures.md`, "Painting materials onto surfaces".

## Limits

- A model's surfaces less than a slice (0.5 units) apart that face the same way share paint, and a triangle reads the slice of its middle, so a big triangle crossing slices can show a step where paint ends. Scripts paint a model on its box's nearest side, as a part.
- Atlas mipmaps can bleed across rectangles far away.
- A painted item doesn't glow (the terrain pipeline has no emission).
- Weathering ages a painted part layer by layer, each by its own material ([weathering](weathering.md#how-its-drawn)); weather (wet, snow) on it is the terrain's.
- Layers whose textures match but whose tints differ are kept as separate arrays.
- A wall's brushed paint stays where it was in the wall's frame when the wall is made longer or shorter (it's in units from its middle); a room's paint follows the room.
- A wall with more paint colours than layers (7 in all, the wall's own first) leaves the extra rooms' colours out.
