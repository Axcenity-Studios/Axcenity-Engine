# Wall finishes

The finishes a floor plan's walls can have on their outside and inside (`procedural` `floor_plan/wall_sides.rs`): sixteen from Paul's two reference sheets, and eleven more outside ones from the building gap list (cut stone, ledgestone, concrete block, painted and limewashed brick, adobe; half-timber, shiplap, tongue and groove, fish-scale shingles, log wall). The editor builds them in (`crates/editor/src/app/wall_finishes.rs`) and writes a finish's maps (`assets/textures/finishes/`) and a material file (`assets/materials/finishes/<Name>.material.json`) into the project the first time one is used, so projects stay self-contained.

Each finish has three 1024 × 1024 JPEG maps, one copy covering a part's `TileSize` (8 units, 2.8 m), with whole repeats inside it so bricks, boards and tiles come out about their real size:

- `<name>_color.jpg`: the finish as it looks (sRGB). The part's `Color` tints it, so white shows it as pictured; lap siding and drywall are white, so a tint paints them.
- `<name>_normal.jpg`: the OpenGL normal map.
- `<name>_rough_ao.jpg`: roughness in red, ambient occlusion in green, metalness in blue (linear).

`brick_units.json` and `fieldstone_units.json` are each brick's or stone's outline over one copy of the map, in units across and up from its bottom left, traced from the set's displacement map (`bake.py` `units`; brick's are the rectangles `standard_brick` lays), so the wall's 3D bricks and stones (`floor_plan/wall_sides/relief/units.rs`) stand where the picture draws them. `ashlar_units.json` is found course by course (`coursed_units`: bed joints, then each course's head joints), and `ledgestone_units.json`, `concrete_block_units.json`, `painted_brick_units.json`, `half_timber_units.json` and `fish_scale_shingles_units.json` are written as the script draws the stones, blocks, bricks, timbers and shingles. Limewashed brick uses the red brick's.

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
| `awning_canvas_*` | drawn by `bake.py` (plain weave of 1.4 mm threads; one copy is 0.35 m, not 2.8: its material file repeats it 8 times, `crates/editor/src/app/awning_canvas.rs`) | |
| `cathedral_glass_*` | drawn by `bake.py` (rolled glass for leaded and stained lights, near white so a piece's colour stains it: soft wavy streaks along the roll, broad clouding, ripples about 2 cm apart; one copy is 0.7 m: its material files repeat it 4 times, `crates/editor/src/app/glass_finishes.rs`) | |
| `venetian_plaster_*` | ambientCG Plaster005, brought to warm taupe | 1 |
| `ashlar_*` | ambientCG Bricks038 (cut limestone, 0.28 m courses), most of its small dark pits filled (`filled_pits`) | 1 |
| `ledgestone_*` | drawn by `bake.py` (split stones 3.5 to 16 cm tall, dry-stacked almost touching (3 mm gaps), broken corners, ragged edges and stepped split faces in tan, rust, buff, brown or grey), each face the grain of ambientCG Rock030 | |
| `concrete_block_*` | drawn by `bake.py` (40 × 20 cm blocks, 1 cm tooled joints in a grey mortar close to the blocks'), each face a piece of ambientCG Concrete017 | |
| `painted_brick_*` | drawn by `bake.py` (modular bricks in running bond, every course the same height, white paint filling the joints and rounding the arrises), the faint grain of ambientCG Bricks060 | |
| `limewashed_brick_*` | `brick_*` (cut from Bricks101) under a limewash drawn by `bake.py`, brick by brick: a few nearly bare in loose clusters, some thin, most well covered | |
| `adobe_*` | drawn by `bake.py`: warm earth orange with soft broad swells and a few fine cracks, the fine grain of ambientCG Plaster006 | 1 |
| `half_timber_*` | drawn by `bake.py`: dark oak timbers (the grain of ambientCG Wood026) framing cream lime plaster (ambientCG Plaster003) in plain bays: a beam at the foot, a post every 0.7 m and a rail a little over a metre up | |
| `shiplap_*` | drawn by `bake.py`: 17.5 cm boards over a 1 cm shadow gap, one butt joint a course, painted white over the faint grain of ambientCG Wood048, so a tint paints it | |
| `tongue_and_groove_*` | drawn by `bake.py`: 14 cm upright boards butting at a fine V, clear-finished cedar (the grain of ambientCG Wood026 over drawn streaks), some boards redder, a few knots | |
| `fish_scale_shingles_*` | drawn by `bake.py`: 12.7 cm round-butt shingles, each course over the joints of the one below (its face showing between their butts, a thin shadow under each), painted white over the faint grain of ambientCG Wood048, so a tint paints them | |
| `logs_*` | drawn by `bake.py`: 31 cm courses of round peeled logs in three thicknesses, pale pine with long streaks (and ambientCG Wood063's faint grain), knots and long fine checks, a tight dark joint between | |

Every ambientCG set is by Lennart Demes (https://ambientcg.com), CC0 1.0 Universal (see `LICENSE.txt`); the drawn ones are the engine's own, CC0 too. Remake them all with

```
python3 -I assets/finishes/bake.py --fetch <empty download folder>
```

(add names, such as `ashlar ledgestone`, to make only those and leave the rest byte for byte), then rerun `python3 scripts/asset-credits.py`.
