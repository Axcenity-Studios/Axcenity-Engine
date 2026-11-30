# Grass

Read this when changing a terrain's GPU grass: the `GrassLayer` Instance, how its ground reaches the renderer, the compute pass that places tufts, or how they're shaped and lit. Plan: `docs/research/foliage-grass-seasons.md` (G1, G2); decision: ADR-0053.

## The layer

A `GrassLayer` inside a Terrain (`core/src/class.rs`) is wild grass with weeds, flowers, seed heads and dead brush among it. Its look: `BladeHeight`, `BladeWidth`, `Density` (tufts a square stud where it grows fully), `Clumping` and `ClumpSize` (patches of thick and thin ground), `Lean`, `Curvature`, `WindResponse`, `RootColor`, `TipColor`, `DryColor`, `ColorVariation`, `Dryness` (patches of straw), `Translucency`, the species shares `Weeds`, `Flowers`, `SeedHeads` and `DeadBrush`, `FlowerColor`, `MaxDistance` and `Seed`. Where it grows: `Layer` (a TerrainLayer's name; empty is the whole terrain, a name that isn't there grows nowhere) with `LayerThreshold` (thinning over the 0.2 below), `MaxSlope` and `SlopeFade`, and `Underwater` (off: none under the Terrain's water or painted water). Nothing grows over holes. The Terrain Studio's Materials tab has a Grass section (`editor/src/terrain_studio/grass.rs`, action `app/terrain/grass.rs`) that lists the layers and adds them from presets: Wild Meadow, Lawn, Tall Grass, Dry Steppe, Weedy Field.

## From the world to the draw list

`scene/src/grass.rs` (`GrassCache`, kept in `TerrainCache`, called from `build_draw_list_posed` through `TerrainCache::grass_all`) turns each enabled layer into a `render::GrassField`: its `GrassLook` and an `Arc<GrassGround>`, a grid of one sample per terrain sample holding the ground's world Y and how much grows there (0 to 1, written as -1 minus that when the cell from the sample to +X and +Z is a hole). The grid is kept between frames and only the chunks whose heights, paint or painted water changed are worked out again; anything else about the rules or the terrain (another landscape, size, layer rules, water level) makes it again whole. Its `key` changes whenever it does, which is all the renderer looks at. A preview landscape (an override) grows grass too.

## Drawing

`render/src/renderer/grass.rs` (`GrassPass`, kept in `ScenePipeline::grass`, only when the adapter has compute shaders) uploads each field's ground as an `Rg32Float` texture when its key changes, and each frame:

1. **Places** (`grass_place.wgsl`, after `grass_field.wgsl`): one workgroup per 8-stud tile of the ground within reach. A tile out of the frustum or past `MaxDistance` stops at once. Tufts stand on a world-anchored grid (`1 / sqrt(Density)` studs apart), one at a jittered spot a cell, so nothing crawls as the camera moves. They thin out by whole levels with distance: a cell whose numbers are both multiples of 2^l is of level l, drawn to twice the distance level l - 1 is (the first reach is `MaxDistance × 0.16`, 8 to 32 studs), and each tuft widens as the ones round it thin out and shrinks into the ground over the last fifth of its reach, so nothing pops. A tile walks only the cells of the lowest level it shows. Each tuft's kind comes from the species shares gathered into noise patches (weeds in loose patches, flowers in drifts, dead brush where it's dry); it's written as a 16-byte `Tuft` (root, then kind, near or far shape, fade, widening and seed packed in a word) into one of 8 buckets (4 kinds × near and far shapes), and `atomicAdd` counts it into that bucket's `draw_indexed_indirect` arguments; `grass_cap` clamps the counts to each bucket's room.
2. **Draws** (`grass.wgsl`, after the scene shaders): 8 indirect draws in the depth and normal prepass (`fs_grass_prepass`, marked `PREPASS_LEAF`) and 8 in the scene pass after the solid items. Each tuft's strips are built from `vertex_index` (a blade, a row, a side; `SHAPES` in grass.rs matches `tuft_shape`): curved blades, rosettes, docks and clover, flower and seed-head stalks, dead twigs. Normals point out and up from the tuft, rounded across each blade. Wind is `swayed_by`, the same gust field as plants (`docs/rendering/wind.md`). `fs_grass` lights it with `lit_leaf`, so snow, wetness and the leaf weather path apply (`docs/rendering/weather.md`): `item_middle` and `item_half_size` are the tuft, `in.uv.y` runs 0 at the root to 1 at the tip and `in.surface.z` is dryness (0 green to 1 dead).

Grass is never a `DrawItem`, casts no shadow-map shadow and isn't in the ray traced scene (ADR-0053 D4); ray traced shadows and AO fall on it from the prepass. Nothing collides with it. A renderer without compute shaders draws none.

## Tests

`renderer/grass.rs` checks the shaders with naga, the uniform's layout, the buckets' alignment and corners; `renderer/tests/grass.rs` (GPU) checks grass only where its ground says and that it's in the prepass, and `grass_stills` (ignored) writes stills of a meadow, dry, weedy, lawn, snow, rain and close views (`AXCENITY_GRASS_STILLS=<folder> cargo test -p axcenity-render grass_stills -- --ignored`). `scene/src/grass.rs` checks layers, the kept grid and the layer rules; the editor's `app/terrain/grass_tests.rs` the presets.

## Not yet

From the plan, still to do: a painted density map and a Grass brush, `TerrainPath` strips clearing grass, blades shortening under the snow's depth and the terrain darkening under dense grass (G3), motion vectors for TAA, Hi-Z and cascade-0 shadows (G4), converting grass ScatterRules (G5), and the PC's timing.
