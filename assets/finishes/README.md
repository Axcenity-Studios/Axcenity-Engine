# Wall finishes

The sixteen finishes a floor plan's walls can have on their outside and inside (`procedural` `floor_plan/wall_sides.rs`), from Paul's two reference sheets. The editor builds them in (`crates/editor/src/app/wall_finishes.rs`) and writes a finish's maps (`assets/textures/finishes/`) and a material file (`assets/materials/finishes/<Name>.material.json`) into the project the first time one is used, so projects stay self-contained.

Each finish has three 1024 × 1024 JPEG maps, one copy covering a part's `TileSize` (8 units, 2.8 m), with whole repeats inside it so bricks, boards and tiles come out about their real size:

- `<name>_color.jpg`: the finish as it looks (sRGB). The part's `Color` tints it, so white shows it as pictured; lap siding and drywall are white, so a tint paints them.
- `<name>_normal.jpg`: the OpenGL normal map.
- `<name>_rough_ao.jpg`: roughness in red, ambient occlusion in green, metalness in blue (linear).

`brick_units.json` and `fieldstone_units.json` are each brick's or stone's outline over one copy of the map, in units across and up from its bottom left, traced from the set's displacement map (`bake.py` `units`; brick's are the rectangles `standard_brick` lays), so the wall's 3D bricks and stones (`floor_plan/wall_sides/relief/units.rs`) stand where the picture draws them.

| Files | Source | Copies across a map |
|---|---|---|
| `brick_*` | ambientCG Bricks101, each brick's face cut from it and laid by `bake.py` in running bond (215 × 65 mm bricks, 10 mm joints) | |
| `lap_siding_*` | ambientCG WoodSiding009, brought to white | 2 |
| `board_and_batten_*` | ambientCG WoodSiding005, turned upright | 1 |
| `fieldstone_*` | ambientCG Bricks102 | 1 |
| `stucco_*` | ambientCG Plaster003, brought to warm cream | 2 |
| `wood_shingles_*` | drawn by `bake.py` (cedar, 0.175 m courses) | |
| `concrete_*` | ambientCG Concrete017, with form joints (1.4 m panels) and tie holes drawn over it | 1 |
| `metal_cladding_*` | ambientCG CorrugatedSteel007A, brought to dark charcoal | 2 |
| `drywall_*` | ambientCG PaintedPlaster017, brought to warm white | 1 |
| `floral_wallpaper_*` | drawn by `bake.py` (roses, 0.56 m half-drop repeat) | |
| `geometric_wallpaper_*` | drawn by `bake.py` (octagon lattice, 0.35 m repeat) | |
| `wainscoting_*` | drawn by `bake.py` (raised panels to 0.91 m, plain above; the map's bottom is the floor) | |
| `old_brick_*` | ambientCG Bricks090 | 3 |
| `wood_paneling_*` | ambientCG WoodFloor040 | 3 |
| `subway_tile_*` | drawn by `bake.py` (3 × 6 inch tiles, running bond) | |
| `venetian_plaster_*` | ambientCG Plaster005, brought to warm taupe | 1 |

Every ambientCG set is by Lennart Demes (https://ambientcg.com), CC0 1.0 Universal (see `LICENSE.txt`); the drawn ones are the engine's own, CC0 too. Remake them all with

```
python3 -I assets/finishes/bake.py --fetch <empty download folder>
```

then rerun `python3 scripts/asset-credits.py`.
