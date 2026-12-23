# Terrain blending

Meshes and parts that stand in a Terrain (rocks, walls, posts, a house's footing) blend softly into the ground instead of meeting it in a hard line (Paul's list of 2026-12-23: "Mesh and terrain blending"). Where a part meets the ground it takes the terrain's own look (its layers, the snow, puddles and leaf litter lying there, and its lighting), and fades back to its own surface over a few units, along a ragged edge.

## Using it

- A Part's or MeshPart's `TerrainBlend` (Appearance, units, 0 by default) is how far up from the ground the terrain's look reaches. 0 blends nothing. About 0.5 to 1 suits a rock or a wall; more makes a boulder look half buried.
- Blend into Terrain (ribbon, Combine group) levels and paints the ground under the selection as before, and also gives every selected part that stands on the ground (its bottom within `BLEND_HEIGHT`, 0.75 units, of the selection's) a `TerrainBlend` of 0.75 if it has none (`editor/src/app/terrain_objects.rs`). One undo step.
- A rock or stone inserted from Insert ▸ Nature ▸ Rocks and wood or the Debris Studio gets a third of its height (at most 0.75); sticks and logs none (`editor/src/app/debris.rs` `terrain_blend`, [debris.md](../editor/debris.md)).
- Scripts set it like any property: `rock.TerrainBlend = 1`.

Only a solid part of the standard material that doesn't sway in the wind or move with a pose blends (not glass, water, a surface shader's material, a character, or a model drawn by its clusters with virtual geometry). A part blends into whichever terrain chunks are under it.

## How it's drawn

`scene` gives each part's items `Material::terrain_blend` (`draw_list.rs`'s `terrain_blend`). Each terrain chunk's `TerrainSurface` carries a `TerrainGround`: its heights as a third texture made with its weights (`terrain.rs`'s `weight_textures`, so it's remade when they are, on the streaming thread too), each sample's height 0 to 1 over the terrain's `height_range` in 24 bits (`render::terrain_ground_texel`: red the highest byte), read exactly, and where its first sample lies.

`render` plans the blend with the frame's draws (`plan_part` in `renderer/lighting.rs`): each item in view that blends (`blends_into_terrain`) and each chunk in view with a ground (`DrawPlan::terrain_blends`). `renderer/terrain_blend.rs` pairs each item with each chunk its bounding sphere reaches over (nearest the camera first, at most 1024 draws a frame) and, in the scene pass right after the solid items, draws the item's mesh again once per chunk with `vs_terrain_blend`/`fs_terrain_blend` (`terrain_blend.wgsl`, compiled into the terrain shader):

- Group 1 is the chunk's terrain bind group; group 2 its heights and one uniform buffer of each draw's values (the chunk's first sample, its spacing and sample counts, the blend height) at a dynamic offset. The heights only go up to the GPU while the last frame planned something that blends (`TerrainBlendPass::wanted`), so a world without blending keeps none.
- The vertex shader places the item's corners by its transform alone (hence still, unposed items only) and draws a hair toward the camera (`TERRAIN_BLEND_BIAS`, as decals do), over the item with the see-through blend and no depth write.
- The fragment shader leaves out pixels outside the chunk's own cells (so a pixel is blended once), finds the ground's height under it (bilinear, as the chunk's mesh is) and lifts it by the snow as `vs_terrain` does, and covers it by `1 - smoothstep(0, 1, height above the ground / TerrainBlend + noise)`. It shades the chunk's layers there (`blended_layers`, shared with `fs_terrain`) on the item's normal turned toward the ground's by that share, with every layer triplanar (`terrain_triplanar`) so a planar layer doesn't streak up the item's sides, and lights them with `light_ground`, premultiplied.

## Limits

- Ray traced reflections, the path tracer and the reflection probes see the part without its blend.
- Under snow with a thickness, the faces of a part that face up are lifted by the snow (`item_vertex`), so the blend isn't drawn on them; the sides are.
- A part over a hole in the terrain blends to the heights across the hole.

## Tests

- `renderer/tests/terrain_blend.rs`: a block standing in a red-brown terrain takes the ground's colour at its foot with a blend height, and keeps its own higher up (GPU, skipped without an adapter).
- `renderer/terrain_blend.rs`: which chunks an item's sphere reaches over.
- `editor/src/app/terrain_object_tests.rs`: Blend into Terrain gives the floor on the ground a blend and leaves the roof without one.
