# Weathering

A `Weathering` ages what it's in: moss and lichen on what faces up and near the ground, damp rising from the foot of walls, rust on metal, paint flaking off, and grime streaked down from tops and splashed up from the ground. It changes only how surfaces are drawn: no parts, no textures, no saved data. Insert it from Insert ▸ Weathering on a selected Model, Folder, FloorPlan or part (it goes into that), or with nothing selected (it goes into Lighting and ages the whole world).

## The object

**Weathering**: `Enabled` (true), `Age` (0.5), `Moss` (0.6), `Damp` (0.6), `Rust` (0.6), `PeelingPaint` (0.5), `Grime` (0.6), all 0 to 1; `DampHeight` (3 units, up to 50); `FollowsClimate` (true); `Seed` (0).

- **Which one counts.** A part is aged by the nearest Weathering: one among its own children, else its parent's, and so on up to the Workspace, else Lighting's. The nearest wins even when it is off, so a disabled Weathering in a Model keeps a world-wide one off that Model (`core::weathering::governing`).
- **Age** brings each layer in at its own time (`onset`): grime first (by 0.45 it is all there), then damp (0.05 to 0.55), rust (0.1 to 0.7), moss (0.2 to 0.9) and peeling paint last (0.25 to 0.85). Each share is the most that layer reaches.
- **Materials** take each layer in their own measure (`core::weathering::takes`): painted `Plastic` peels to plaster and `Wood`/`WoodPlanks` to grey wood; brick, concrete, slate and granite take the most moss and damp; `Metal` rusts and takes hardly any moss and no damp; glass only takes grime; `Neon`, `Ice` and `Sand` take nothing. A MeshPart left on Plastic counts as a model (`MODEL_TAKES`: rust on its metal pixels, a little peeling), unless every piece of its model names one built-in Material (a floor plan's swept trim, a roof covering's ridge tiles, a Sketch's Extrude): then it takes what that Material does, so a slate roof's caps moss as its slates (`draw_list::model_made_of`; test `a_mesh_part_whose_model_names_a_built_in_material_ages_as_that`).
- **Climate.** With `FollowsClimate` and a `Climate` in Lighting, moss, damp and rust are scaled by the year (`climate_growth`): wetter (the seasons' `PrecipitationChance` weighted by length) and milder (share of the year with a mean between 2 and 25 °C) grows more. A temperate forest gives moss about 0.84 of its share, arid about 0.39. Peeling and grime don't follow it.
- **Ground.** Damp rises from the bottom of what the Weathering is in (a house's foundation), measured again every 30 frames; from Lighting or the Workspace, from each part's own foot.

## How it's drawn

`scene/src/aging.rs` finds each parent's Weathering once (`AgingScopes::of`) and, in `add_instance`, gives each base part's draw items `render::Aging` (`Material::aging`) from `core::weathering::aging`. The retained draw cache's key includes the scopes' signature, so changing a Weathering rebuilds the kept items once (animating `Age` every frame rebuilds them every frame). `scene/src/weather.rs` keeps the weather field when any Weathering exists, so sheltered spots are known in dry weather too.

The renderer packs it into the material uniform (`MapsUniform::aging`, `aging_place`; zero for water, terrain, see-through and non-standard shading) and `aged` in `render/src/aging.wgsl` (`aged_by` takes the two values as arguments, for a pass that isn't one material's: a painted part's layers in `terrain.wgsl`, below) changes the base colour, metalness, roughness and normal before lighting. Every layer is `aging_layer`: world-space fractal noise thresholded by how likely the layer is at that spot, with a soft edge:

- **Rust** on metal pixels: patches, heavier low down and on tops, with runs streaking down and an orange halo.
- **Peeling** on painted pixels: flakes with a lighter lip, chalky faded paint around them, plaster or grey weathered wood under.
- **Damp**: darker and smoother from the ground up to a wandering reach under `DampHeight`, darkest at the foot.
- **Grime**: rain streaks down walls, a splash band up to 1.2 units, dirt settled in cavities, under shelter and on tops.
- **Moss and lichen**, last: on what faces up and near the ground, more where the weather field says it's sheltered and in hollows, flattened normals and higher roughness.

`render/src/renderer/tests/aging.rs` checks a wall gets greener, rustier, darker and peels, and that no aging draws as before. `core/src/weathering_tests.rs` and `scene/src/aging_tests.rs` check the rules above.

**Painted parts** ([surface paint](surface-paint.md)) are drawn by the terrain pipeline, so they age there: `scene` `aging.rs` gives each layer its own `Aging` by its material (the part's own look by the part's, a PaintLayer by its `Material`, a room's wall paint as SmoothPlastic) in `TerrainLayers::aging`, with the ground always set (the scope's, else the part's bottom: the terrain pass has no item bottom). The terrain uniform carries each layer's moss, damp, rust and peel (`aging`) and grime (`variation.w`), and the place (`aging_place`); `fs_terrain` blends them by the layers' shares and calls `aged_by` once before lighting. So moss grows on painted brick and not on the painted metal beside it. `aged` now lives in `shader.wgsl` (it reads the material uniform) and `weathered_wood` in `aging.wgsl`, so the terrain shader can include `aging.wgsl`. Tests: render `a_painted_wall_ages_layer_by_layer` (GPU), scene `a_weathering_ages_each_painted_layer_by_its_own_material`.
