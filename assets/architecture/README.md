# Architectural materials

Materials for the insides and outsides of buildings, built into the editor (`crates/editor/src/app/architectural_materials.rs`): the material picker shows them in groups of their own (Floors, Trim & doors, Counters & wet areas, and Porch & site), and picking one writes its maps (`assets/textures/architecture/`) and a material file (`assets/materials/architecture/<Name>.material.json`) into the project, so projects stay self-contained.

The conventions, so the set stays small and alike:

- **One copy at its real size.** Each material's three maps (1024 × 1024 JPEG) hold one copy of it, and the editor's list gives the real width that copy covers (`size_m`, from the source's own measurements, or estimated where it gives none). The material file repeats the maps `2.8 / size_m` times over a part's `TileSize` (8 units, 2.8 m), so planks and tiles come out at their real size on any part or room floor without changing its tiling.
- **Light, even colours to tint.** Carpet, vinyl, porcelain and the like are brought to a light neutral (`bake.py`, the colour column): the part's or floor's Color tints them, so one material gives every colour. Woods and stones keep the photo's own colours.
- **Three maps, one way round.** `<name>_color.jpg` (sRGB); `<name>_normal.jpg`, OpenGL (green up; both sites' `nor_gl` / `NormalGL` maps); `<name>_rough_ao.jpg`, roughness in red, ambient occlusion in green and metalness in blue (linear). No height maps. Normal maps are saved at full colour resolution and dithered, since a nearly flat glossy floor shows JPEG blocks in its shine otherwise.

| Material | File prefix | Source | One copy |
|---|---|---|---|
| Light oak planks | `light_oak_planks` | Poly Haven laminate_floor_02, each board its own tone with a clear joint | 1.7 m |
| Dark walnut planks | `dark_walnut_planks` | ambientCG WoodFloor064, brought to walnut brown, each board its own tone with a clear joint | 1.5 m (estimated) |
| Herringbone parquet | `herringbone_parquet` | Poly Haven herringbone_parquet | 3.4 m |
| Large porcelain tile | `large_porcelain_tile` | drawn by `bake.py` (0.6 m tiles, 3 mm joints) | 2.4 m |
| Checkerboard tile | `checkerboard_tile` | ambientCG Tiles074 | 2.1 m |
| Terracotta tile | `terracotta_tile` | Poly Haven terracotta_floor_tiles, brought to fired orange | 2.08 m |
| Hexagon mosaic | `hexagon_mosaic` | ambientCG Tiles071 | 0.45 m |
| Travertine slab | `travertine_slab` | ambientCG Travertine009, each 0.6 m slab cut from its own part of the stone, joints drawn | 1.2 m |
| Low-pile carpet | `low_pile_carpet` | ambientCG Carpet016, brought to light beige | 1.7 m |
| Loop carpet | `loop_carpet` | ambientCG Carpet015, brought to light grey | 0.4 m (estimated) |
| Polished concrete | `polished_concrete` | drawn by `bake.py` (soft clouds, faint cut aggregate, satin) | 2 m |
| Garage epoxy | `garage_epoxy` | Poly Haven garage_floor, levelled under a glossy coat, with fine chips drawn in it | 1.89 m |
| Vinyl sheet | `vinyl_sheet` | Poly Haven linoleum_brown, brought to light grey | 2 m |
| Painted wood | `painted_satin_wood` | Poly Haven white_maple_veneer, painted off-white: its grain only in the normal map, faintly, turned to run up | 1 m |
| Stained oak | `stained_oak` | Poly Haven oak_veneer_01 | 1.83 m |
| Dark walnut | `dark_walnut` | Poly Haven american_walnut_veneer, brought to walnut brown, turned to run up | 1 m |
| Matte black metal | `matte_black_metal` | drawn by `bake.py` (powder coat, faint orange peel) | 0.5 m |
| Brushed brass | `brushed_brass` | drawn by `bake.py` (scratches up the map, metal) | 0.5 m |
| Brushed stainless | `brushed_stainless` | drawn by `bake.py` (scratches up the map, metal) | 0.5 m |
| Clear glass | `clear_glass` | drawn by `bake.py`; its material file makes it 15% opaque | 1 m |
| Frosted glass | `frosted_glass` | drawn by `bake.py` (fine etched grain); 85% opaque, since the renderer draws what is behind see-through parts sharp, not blurred | 1 m |
| Honed quartz | `honed_quartz` | ambientCG Marble021 | 1.2 m (estimated) |
| Soapstone | `soapstone` | ambientCG Marble016, brought to soapstone's grey-green | 1.2 m (estimated) |
| Terrazzo | `terrazzo` | ambientCG Terrazzo005 | 0.6 m (estimated) |
| Butcher block | `butcher_block` | Poly Haven white_maple_veneer, cut by `bake.py` into oiled maple strips 35 to 45 mm wide, each its own tone, with glue lines and staggered end joints | 0.6 m |
| Subway tile | `subway_tile` | drawn by `bake.py` (glossy 75 × 150 mm tiles in running bond, 2 mm joints) | 0.6 m |
| Deck boards | `deck_boards` | Poly Haven wood_floor_deck, evened and brought to a mid brown, each board slid along itself, one gentle tone down its length and a dark gap beside it, turned to run up | 1.8 m |
| Stamped concrete | `stamped_concrete` | Poly Haven stone_pathway's pattern, in one warm grey, pressed shallower | 1.95 m |
| Bluestone flagstone | `bluestone_flagstone` | Poly Haven slate_driveway, its mortar brought to grey | 2.09 m |
| Brick pavers | `brick_pavers` | Poly Haven brick_floor_02, brought to clay red | 1.87 m |
| Pea gravel | `pea_gravel` | Poly Haven gravel_floor_02 | 2 m |
| Poured concrete | `poured_concrete` | Poly Haven concrete_wall_006, evened, lightened to a warm neutral grey, its occlusion lifted | 2 m |
| Formed concrete | `formed_concrete` | Poly Haven concrete_wall_008 (plywood form panels and tie holes), a little evened, its panel lines, tie holes and pits darkened from its occlusion, brought to the poured concrete's warm neutral grey, its occlusion lifted | 2.71 m |
| Honed granite | `honed_granite` | ambientCG Granite002A, its broad light and dark patches mostly taken out so it doesn't show where it repeats | 1 m (estimated) |
| Galvanized steel | `galvanized_steel` | Drawn by `bake.py`: dull neutral grey zinc in spangles about 1.5 cm across, each its own shade and sheen, rough and only partly metal (weathered zinc scatters light rather than mirroring the sky) | 0.5 m |
| New deck boards | `new_deck_boards` | The deck boards' Poly Haven wood_floor_deck, made the same way but brought to a light honey brown, as new pressure-treated lumber | 1.8 m |
| Painted lap siding | `painted_lap_siding` | Drawn: eight 150 mm courses each lapping the one below with a shadow under its edge, painted off-white, their faint grain from the painted wood's maps turned to run along | 1.2 m |
| Painted board and batten | `painted_board_and_batten` | Drawn: three 400 mm boards with a 64 mm batten over each joint, painted off-white, their faint grain from the painted wood's maps, each batten slid on its own | 1.2 m |

Licence of every set: CC0 1.0 Universal (see `LICENSE.txt`). Remake them all with

```
python3 -I assets/architecture/bake.py --fetch <empty download folder>
```

then rerun `python3 scripts/asset-credits.py`. A new material needs a row in `bake.py`, here, in `LIBRARY` and in `ARCHITECTURE_MAPS` in `scripts/asset-credits.py`.
