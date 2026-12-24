---
title: Terrain
type: system
status: current
implementation: implemented
crates: [terrain, core, scene, physics, project, procedural]
source: [crates/terrain/src/lib.rs, crates/terrain/src/brush.rs, crates/terrain/src/brush/scatter.rs, crates/terrain/src/brush/scatter_mask.rs, crates/project/src/scatter_palettes.rs, crates/terrain/src/generate.rs, crates/terrain/src/tiles.rs, crates/terrain/src/erosion.rs, crates/terrain/src/mesh.rs, crates/terrain/src/files.rs, crates/terrain/src/job.rs, crates/terrain/src/volume.rs, crates/core/src/terrain.rs, crates/scene/src/terrain.rs, crates/scene/src/foliage.rs, crates/procedural/src/terrain_scatter.rs, crates/procedural/src/paths.rs, crates/procedural/src/obstacles.rs, crates/terrain/src/biomes.rs, crates/project/src/world_presets.rs, crates/project/src/terrain_files.rs, crates/scene/src/terrain_water.rs, crates/script/src/terrain.rs, crates/net/src/terrain_sync.rs, crates/scene/src/grass.rs]
docs: [docs/terrain.md, docs/editor/scatter.md, docs/rendering/grass.md, docs/rendering/terrain-blend.md, crates/terrain/CLAUDE.md]
verified: 2026-12-02
verified_commit: 51d15fd8
tags: [system/terrain]
---

# Terrain

> [!summary]
> A `Terrain` Instance holds `TerrainData` (`core`): a height grid, paint (material layers blended by height, slope and painted weights) and **painted foliage** (scattered props or models, not Instances, visual or solid). `terrain` only computes on that data: brushes with undo records, deterministic generation and erosion, material rules, chunk meshes at several LODs, raycasts, file codecs and background jobs. `scene` meshes and draws it (chunks on a worker), `physics` collides with a heightfield, `project` reads and writes `heights.png`, paint maps, `foliage.json` and `holes.png`. **Implemented.**

## Architecture

```mermaid
flowchart LR
  TD[(core::TerrainData)] --> TB[terrain: brush, generate,<br/>erosion, materials]
  TB --> TD
  TD --> MESH[terrain::mesh chunks<br/>split cells like parry,<br/>stitched where levels meet]
  MESH --> SC[scene TerrainCache:<br/>levels, then meshes; weights;<br/>foliage draw]
  SC --> WA[terrain water: a flood item per chunk<br/>below WaterLevel, a mesh of<br/>painted cells per chunk]
  TD --> PH[physics heightfield + colliding foliage]
  TD <--> PR[project terrain_files: PNG + JSON]
  TD --> SCR[script terrain.rs: GetHeightAt,<br/>GetMaterialAt, water, holes;<br/>Raise, PaintMaterial, CutHole, SetWater]
  SCR --> TSY[net terrain_sync.rs:<br/>changed chunks to players]
```

Chunk meshes (`terrain/src/mesh.rs`, `scene/src/terrain.rs`): each frame the scene picks every chunk's level of detail (by distance, full detail for a chunk with holes), then builds each chunk so its sides meet its neighbours': a side next to a finer chunk takes that chunk's samples and fans its cells out to them, so the surface is watertight across every seam with no T-junctions, and a full-detail chunk is never changed (it stays exactly the collider). There are no skirts: until 2026-11-16 every chunk hung one from each side to hide cracks between levels, and the owner saw them as messy, stepped walls at the terrain's border and slivers at seams. Meshes are quick, so they're built in the frame that needs them, streaming or not; while streaming only the weights are made on the worker. The renderer uploads terrain chunk meshes right away even with background uploads on (the editor's viewport always has them): left to the upload thread, a chunk switching level was missing for a few frames, a sky-coloured square in the ground while the camera moved.

Since LE4 (the 2026-11-13 lighting audit) a Terrain can flood its hollows: `scene/src/terrain_water.rs` draws the renderer's water over every chunk whose lowest ground is below `WaterLevel`. It is drawn only; physics doesn't see it.

Since 2026-11-16 water can also be painted (the Terrain Studio's Water brush, `brush::Operation::Water`): `TerrainData` keeps one water level per cell (in the heights' 0-to-1 units, `NO_WATER` for none, no array until the first paint), with its own per-chunk `water_version` so painting never rebuilds ground meshes, colliders or weights. Undo goes through the same region copies as heights and holes. It saves as an optional `water.png`. The scene builds one mesh per chunk of only the cells that show (ground below the water at some corner, and above the flood if there is one), each cell cut 2 × 2 so it is as fine as the flood's grid, averaging shared corner levels across adjacent cells, feathering exposed unpainted borders via `tangent.w`, and rebuilding when the chunk's (or a direct neighbour's) water, heights or flood level change. Water meshes upload immediately even with background uploads enabled (`ScenePipeline::upload_new`) so active painting never flickers. Waves (`water.wgsl`) combine counter-drifting wind-relative swell patches, a meander warp, swell-to-chop non-linear coupling, gust-modulated capillary micro-ripples, and depth-based shoreline feathering.

Since PW1 (procedural worlds, 2026-11-14) a Terrain can hold `ScatterRule`s that place foliage by height, slope, material layer, clumping and distance from other rules' spots. `procedural::terrain_scatter` places them per 32-sample chunk on a hash grid (one spot per `Spacing` cell from the seed and the cell's number), so chunks are made independently on every device and only those whose ground or rules changed are made again. The result lives in `TerrainData::generated_chunks` beside painted foliage; it is never saved or sent, and changing it bumps `generated_version` (which scene, physics, nav and preload keys include), not `revision`. Bake turns it into painted foliage.

Since PW2, `Biome`s inside a Terrain split it into areas, each with a ground layer and its own ScatterRules. `terrain::biomes` weighs them by height, slope and shared moisture noise with soft edges; a biome's hand paint is its ground layer's paint, so nothing new is stored. `MaterialRules` carries the biomes, laying each ground layer under the layers' own rules, and a rule inside a Biome is scaled by that biome's weight. Since 2026-12-23 the Deciduous Forest preset brings a whole wood floor (leaf litter, ferns, wood sorrel, seedlings, fallen-leaf drifts, moss cushions, twigs, sticks and stones) from built-in plant models in `assets/plants/` that the editor writes into the project; since 2026-12-24 Taiga Forest, Swamp and Desert Dunes add their own grounds and plants the same way (needle litter, bilberry, spruce seedlings, pine cones; swamp mud, cattails, sedges, duckweed; rippled dune sand, dune grass). A biome preset can dig its own shallow pools as painted water when it's added (`terrain::pools`, the Swamp), and ScatterRules keep off painted water unless `Underwater`, or float on it (`Floats`). See `docs/terrain.md`.

Since the Scatter pane (2026-11-16), painted foliage is no longer a Terrain Studio tool: the editor's Scatter pane (ribbon Models group, `docs/editor/scatter.md`) paints a palette, and the brush op is `Operation::Scatter` (`terrain/src/brush/scatter.rs`): each stamp places a weighted random mix of the palette's enabled items with each one's scale range, turn, collide, lean and sink, deterministic for the stroke's seed and the stamp's middle, keeping a minimum spacing from all painted foliage (a hash grid of the instances near the stamp) and skipping holes; erasing takes the palette's items or everything. Palettes are project files, `presets/*.axscatter` (`project::scatter_palettes`). `foliage.json` keeps `lean` and `sink` as optional fields, left out at 0, so old files read the same and baked rule output keeps its lean.

Since 2026-11-23 a palette item has **masks** (`terrain/src/brush/scatter_mask.rs`, `ScatterItem::mask`): noise patches (scale, threshold, contrast, seed), a slope range, a height range and a moisture bias, multiplied into the share of the brush's density the item gets at a spot. Moisture has no simulation behind it: `wetness` is the mean height of two rings round the spot less the spot's own height, as a share of the reach, so a hollow is wet, a rise dry and an even slope neutral. A masked item's chance is rolled against a hash of the stroke's seed and the spot, outside the stroke's random sequence, and before the spot takes spacing: open masks (the default) therefore place exactly what the brush placed before, masking one item moves no other, and `.axscatter` writes `mask` only when it's set (the format is still 1). Masks act under the brush only; there is no fill.

Since PW5, rules keep off anchored parts near the ground (`AvoidParts`, `procedural/src/obstacles.rs`, cached between frames by revision), and generated foliage can lean with the slope and sink (`FoliageInstance::lean`, `sink`, read by the scene and physics). Conform to Terrain and Blend into Terrain (Combine group) set models on the ground and level it under them. Since 2026-12-23 a part's `TerrainBlend` draws the terrain's look up its foot: each chunk carries its heights (`TerrainGround`) and `render`'s blend pass draws a blended part again over each chunk under it, fading out over that height (`docs/rendering/terrain-blend.md`); Blend into Terrain gives the parts it levels the ground under a blend of 0.75.

Since PW7, a Terrain can have holes: a per-cell mask in `TerrainData` (empty until the first hole, saved as optional `holes.png`, changes counted as height changes so undo and chunk versions follow). Hole cells are left out of the drawn chunk (a holed chunk stays at full detail), the parry heightfield (`CELL_REMOVED`), the navmesh's ground, `ground_y`, raycasts and scatter rules, and a holed terrain isn't "solid below" for queries, so a cave of parts under it works. The Holes tool cuts them; built-in `Cliff` and `Rock` props with the Cliff Rocks and Boulders rule presets dress steep ground. `crates/samples/projects/caves` is the walk-in check. Overhangs beyond this wait for the PW8 voxel spike: `terrain/src/volume.rs` holds a signed-distance volume in 32³ chunks (`i8` sixteenths of a voxel, all-air or all-rock chunks a byte), ball brushes and a surface-nets mesher whose chunks meet without gaps, collided as parry trimeshes (`physics::triangle_mesh`). It isn't an Instance yet; `bench_volume_spike` and `bench_volume_colliders` on the PC decide the full build.

Since PW4, a `TerrainPath` inside a Spline keeps scatter rules off its strip (each strip's hash goes into the key of the chunks it reaches), and the editor's Apply flattens and paints under it and Route lays it over hills within a grade (`procedural/src/paths.rs`, `route.rs`; see Splines). Since 2026-11-23 Apply also paints a shoulder layer with a noise-broken outer edge and takes painted foliage off the strip, and rules thin out over `ClearFalloff` past it.

Since 2026-11-27 a landscape can be **tiles**: several Terrains of the same size side by side (`terrain/src/tiles.rs`). No new class: neighbours are found from `Size`, sample counts, `Position.Y` and middles exactly one width or length apart, so a saved project needs nothing new and replication and physics already handled several Terrains. The Terrain Studio's Tiles section adds one on a free side of the edited tile: a copy of it (layers, biomes, rules, water) with a fresh data folder and either the landscape continued (its generator settings with `GeneratorSettings::offset` moved one tile along, made on the job thread) or flat ground, its edges then pinned to every tile it meets and eased back over 16 samples (`blend_edge`); one undo step. The offset is left out of the JSON when zero, so older files and output are unchanged and the generator version stays 1. The scene draws a chunk side against a neighbouring tile at full detail, so seams don't crack. Brushes still edit one tile, and seams aren't stitched again after later sculpting (`stitch` exists for that).

Since PW3, world presets (`.axworld`, `project/src/world_presets.rs`) save and restore a whole setup: generator settings, the layers, biomes and rules (as prefab JSON, heights scaled to the target terrain) and the water. Six are built in (the editor makes them from its presets); a project's own live in `presets/`.

Since 2026-11-29 (realism pass RP4) each TerrainLayer has `MacroVariation` (0 to 1, default 0.3): `terrain.wgsl`'s `macro_drift` shifts the layer's brightness, saturation and roughness in world-space noise patches about 90 and 25 units across, so a large field of one layer isn't one flat tone at a distance. `AXCENITY_NO_TERRAIN_COLOUR` turns it off for A/B checks. (Its first build also had `AntiTiling`'s turned copy bring its height, roughness and occlusion along; that tap was most of its 0.26 ms in Desert Homestead's crane view and was dropped.) Old worlds get the default 0.3, so their ground changes a little.

Since 2026-12-06 (realism roadmap) a TerrainLayer with a `HeightMap` can set `ParallaxDepth` (units, 0 to 0.5, default 0): `terrain.wgsl`'s `parallax_uv` marches the view ray through the height map (parallax occlusion mapping) within 40 units of the camera, so raised stones hide the ground behind them. Opt-in, so existing worlds draw and cost the same; depth isn't written to the depth buffer (`docs/terrain.md`).

Since 2026-11-30 (foliage plan G1, G2) a Terrain can hold `GrassLayer`s: wild grass with weeds, flowers, seed heads and dead brush, generated on the GPU around the camera each frame and never `DrawItem`s or saved plants ([ADR-0053](../Architecture/Architecture-Decisions/ADR-0053-Foliage-Data-Per-Corner-And-Grass-Generated-On-The-GPU.md)). `scene/src/grass.rs` keeps each layer's ground as a sample grid (height, how much grows by `Layer`, slope and water, holes marked) and remakes only the chunks whose heights, paint or painted water changed; the renderer places tufts in a compute pass and draws 8 indirect draws a pass (`docs/rendering/grass.md`). The Terrain Studio adds layers from presets (Wild Meadow, Lawn, Tall Grass, Dry Steppe, Weedy Field, and since 2026-12-02 Wildflowers and Reeds). Since 2026-12-04 grass shades itself and the ground under it, bends in its own wind waves, is toned by `Saturation` and `Brightness`, and stays full farther out (`docs/rendering/grass.md`).

Since 2026-12-02 grass can be painted: the Terrain Studio's **Grass** brush (`brush::Operation::Grass`) paints a grass type where it grows. Each painted type is a GrassLayer with a `PaintSlot` (1 to 8) naming one of the terrain's eight painted grass slots; `TerrainData` keeps `GrassWeights` (one byte a slot, adding up to at most 255) per sample, nothing until the first paint, with its own per-chunk `grass_version`, so painting grass remakes only that layer's ground grid in the changed chunks, never ground meshes, colliders, weights or painted foliage (`revision_for_foliage`). Undo goes through the same region copies as heights and water; it saves as optional `grass-1-4.png` and `grass-5-8.png`, travels in script terrain patches (protocol 21) and in Collaborate's join snapshot. Grass sways in `GlobalWind`, and the first painted type in a calm world sets a light breeze in the same undo step (`docs/terrain.md`, painted grass).

```mermaid
flowchart LR
  SR[ScatterRule children] --> TS[procedural::terrain_scatter<br/>per chunk, hash grid]
  TD[(TerrainData heights, paint)] --> TS
  TS --> GEN[(generated per chunk,<br/>not saved)]
  GEN --> DRAW[scene foliage: only changed chunks rebuilt]
  GEN --> PHN[physics, nav, preload via all_foliage]
```

## Performance

**Measured** (scatter rules, cloud container, release): a 2,048-unit forest of 348,428 plants in 1,024 chunks places in 122 ms, costs 0.06 ms a frame idle, and a sculpt stroke remakes 16 chunks in 2.4 ms (`bench_forest_on_a_2048_stud_terrain`). **Measured** (rendering baseline, RX 9070 XT): a 2,048-unit terrain with 20,000 plants was CPU-bound (5,135 draw calls, `ScenePipeline::draw` 12 ms) before culling and foliage cull distances; foliage cull distances by kind (grass 120 units, flowers 150, bushes 300, trees 800) and shadow reach (35%) followed. **Expected** (RP4): macro variation is arithmetic on noise in the terrain shader plus one more surface-map sample per layer where `AntiTiling` is on, well under 0.1 ms at 1440p; PC numbers pending. **Measured** (owner's biome patches): two scanned oaks are about half the triangles (project memory).

## Testing

42 tests in `terrain`; `bench_terrain_with_foliage` (player, ignored). Biomes: 6 tests in `terrain/src/biomes_tests.rs`, one in `procedural`, editor `app/terrain/biome_tests.rs` and a Terrain Studio drawing test. Holes: tests in `core` (regions and resizing), `terrain` (files, mesh, raycast), `physics` (a ball falls through, filling catches the next), `nav` (a cave floor under holed ground is walkable), `project` (saved and removed), editor `app/terrain/tests.rs` (the brush and undo), and `crates/samples/projects/caves/tests/cave.spec.lua` (walks in). Tiles: `terrain/src/tiles_tests.rs`, the generator's offset test, scene `neighbouring_tiles_meet_at_full_detail_along_their_seam`, editor `app/terrain/tile_tests.rs` and the Tiles section's drawing test. Scatter rules: 8 tests in `procedural/src/terrain_scatter_tests.rs`, `bench_forest_on_a_2048_stud_terrain` (ignored), scene foliage and editor `app/terrain/scatter_tests.rs`.

## Development guidance

- Generators are deterministic for a seed and `GENERATOR_VERSION`; bump the version when output changes. Version 2 (2026-12-24) gave dunes a gentle windward side and a steep slip face; settings saved as version 1 keep the rounded dunes.
- Render triangles must split cells like parry's heightfield (`mesh.rs`) so collision matches what's drawn; stitching changes only the coarser side of a seam.
- A chunk's mesh depends on its neighbours' levels: its key includes its sides' levels (`side_lods`), and the scene picks every level before building any mesh.
- `terrain` depends only on `core`: no UI, GPU or file access.

## Related documentation

`docs/terrain.md`; [Specialized editors](../Editor/Specialized-Editors.md#terrain-studio); [Splines and procedural](Splines-and-Procedural.md) (Flatten Terrain Along); the procedural worlds plan (scatter rules, biomes, presets, roads, buildings, mesh terrain proposal): `docs/research/procedural-worlds.md`
