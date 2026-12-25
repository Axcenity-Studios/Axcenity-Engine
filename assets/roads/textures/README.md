# Road textures

The photographed asphalt and cobblestones a TerrainPath's road surface is drawn with (`crates/procedural/src/roads.rs`). The editor embeds the maps (`crates/editor/src/app/roads.rs`) and writes them, with a material file `assets/materials/Asphalt.material.json` (or `Cobblestone.material.json`), into a project the first time a road with that surface is drawn or inserted; the road's `SurfaceMaterialVariant` names that file. Sidewalk slabs and curb ramps are drawn in broom-finished concrete, written the same way as `assets/materials/SidewalkConcrete.material.json` the first time a road lays a sidewalk, and curbs in formed concrete, `assets/materials/CurbConcrete.material.json`, the first time a road has curbs; a boardwalk's boards use the built-in Wood.

A bridge's cast concrete (piers, caps, girders, deck edges, parapets, abutments) and a steel girder bridge's weathering steel girders are drawn with `bridge_concrete_*` and `weathering_steel_*` (`crates/procedural/src/structures/bridges.rs`): the editor writes them, with `assets/materials/BridgeConcrete.material.json` and `WeatheringSteel.material.json`, into a project once a road lays such a bridge. The concrete is a photo of plywood form panels with their joints and tie holes, greyed, with rain stains run down it by `bake.py` (thin streaks over a few broad faint ones, wrapping round); it covers 4.9 m a copy, so the panels come out the size of plywood sheets. The steel is a dark brown rust patina, 2.2 m a copy.

The sets are from ambientCG and Poly Haven, CC0 1.0 Universal (see `LICENSE.txt`; credit isn't required, but appreciated). `bake.py` makes the files from their 1K JPEG maps:

```
python3 -I assets/roads/textures/bake.py --fetch <empty download folder>
```

- `<surface>_color.jpg`: the colour (sRGB), with its broad light and dark patches taken out (they show as a grid where the map repeats), less of them for the stones. The asphalt's pale stones are toned down a fifth against their surroundings (and their glint in the roughness with them): at full contrast they read as salt-and-pepper speckle up close in a low sun. The asphalt is brought to an average of 0.37 (sRGB; about 0.12 of the light it gets is reflected, as old, sun-bleached asphalt does) and warmed a touch (green ×0.99, blue ×0.97): the lighter, dusty grey of an old town road, as Paul's road sheet shows it, where the photo's darker grey read bluish under the sky.
- `<surface>_normal.jpg`: the OpenGL normal map (`nor_gl`, `NormalGL`).
- `<surface>_rough_ao.jpg`: roughness in red and ambient occlusion in green: the cobblestones' from Poly Haven's `arm` (its green and red); the asphalt's made from its stones, as its set has no occlusion and a striped roughness scan (the binder matte, the stones' tops a little smoother, darker and rougher in the gaps found from its height map).

The asphalt photograph covers about 1.2 m (3.4 units: its stones are a few millimetres across, a little over a millimetre a pixel, so they catch a low sun close up) and the cobblestones 2.4 m (6.9 units); each material file's `tiling` fits it to the road's texture coordinates, 8 units a copy. The cobblestones' file turns it a quarter turn, so the rows of stones run across the road, as they're laid.

| Files | Set | Authors |
|---|---|---|
| `asphalt_*` | Asphalt 015 (https://ambientcg.com/view?id=Asphalt015), ambientCG | Lennart Demes |
| `cobblestone_*` | Cobblestone Floor 03 (https://polyhaven.com/a/cobblestone_floor_03) | Rob Tuytel |
| `bridge_concrete_*` | Concrete Wall 008 (https://polyhaven.com/a/concrete_wall_008) | Dario Barresi, Charlotte Baglioni |
| `weathering_steel_*` | Rust Coarse 01 (https://polyhaven.com/a/rust_coarse_01) | Dimitrios Savva, Rico Cilliers |

The sidewalk concrete (`sidewalk_*`) is the engine's own, made from random numbers by `sidewalk.py` (`python3 -I assets/roads/textures/sidewalk.py`), CC0 like the rest. Its maps cover 1.5 m, one slab: sand grains a millimetre or two across, the broom's fine ridges and grooves running down the picture (the texture's V: across the sidewalk, and along the curb on a curb ramp, as a broom is drawn over wet concrete for grip), each sweep a little stronger or weaker, pores the broom opened, and a faint trowel wave. Its grey averages 0.62 in linear light, like the built-in materials, so a sidewalk's colour is the colour it shows.

The curb concrete (`curb_*`) is the engine's own too, made by `curb.py` (`python3 -I assets/roads/textures/curb.py`): a curb is slipformed or cast against forms and floated, not broomed, so its maps (1.5 m each way) are smoother and denser than the sidewalk's: sand grains, the float's long, faint strokes along the curb (the texture's U), the small air voids (bug holes) a form leaves, the aggregate showing a little where the paste wore, and a broad soft mottle. Its grey averages 0.62 in linear light too.

The brick pavers (`pavers_*`) of a planting strip are the engine's own too, made by `pavers.py` (`python3 -I assets/roads/textures/pavers.py`) and written as `assets/materials/BrickPavers.material.json`: 200 by 100 mm pavers in running bond, their long sides along the strip (the texture's U), each a little lighter, darker, redder or browner, with a 4 mm chamfer and 4 mm joints of dark sand 6 mm down. The maps cover 1.2 m each way; the material file hides its repeats with lighter and darker patches only, so the joints stay lined up.

The worn road paint (`road_paint_*`) of bike lane markings (the green and the bicycle symbols, arrows and buffer hatching) is the engine's own too, made by `road_paint.py` (`python3 -I assets/roads/textures/road_paint.py`) and written as `assets/materials/WornRoadPaint.material.json`: a pale film over the asphalt's stones, which show through it as bumps, worn off the highest stone tops in specks and in a few broader thinned patches. It's matte (roughness about 0.8, as worn thermoplastic is, rougher still where worn bare): glossier paint glared almost white looking into a low sun. The maps cover 1.2 m each way; a marking's colour (white, or green) tints it.
