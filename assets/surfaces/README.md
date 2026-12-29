# Built-in material textures

The photographed looks of the built-in part materials Wood, WoodPlanks, Marble, Concrete, Brick, Fabric and Sand. The engine embeds them (`crates/scene/src/surfaces.rs`); Granite, Slate, Metal, Ice and Rubber are worked out in code there instead.

Every pattern is grey: the part's `Color` is the colour it shows, and the material adds only its pattern, bumps and shine. Each grey averages the same brightness (0.62 in linear light), so a part looks about the colour it's given whatever its material.

Every set is from Poly Haven, CC0 1.0 Universal (see `LICENSE.txt`; credit isn't required, but appreciated). `bake.py` makes the files from Poly Haven's 2K JPEG maps:

```
python3 assets/surfaces/bake.py --fetch <empty download folder>
```

Each set has three 1024 × 1024 JPEG maps:

- `<name>_color.jpg`: the pattern in grey (sRGB), from the `diff` map's brightness, with its broad light and dark patches taken out (they show as a grid where the map repeats).
- `<name>_normal.jpg`: the OpenGL normal map (`nor_gl`).
- `<name>_rough_ao.jpg`: roughness in red (from `arm`'s green, averaging 0.9 so the part's `Roughness` sets the shine) and ambient occlusion in green (`arm`'s red).

Marble and Wood are also evened out in all three maps (`EVEN` in `bake.py`, with `scripts/tile_evening.py`): tiled, Marble's few dark vein clusters made a grid in a low sun and Wood's pale streaks came back in every copy. The broad light and dark (and tilt, and occlusion) wider than 32 texels keep a third of their strength, and the finer detail's contrast is drawn halfway to its average; the grain stays. WoodPlanks keeps its boards: each board's average shade is drawn to 0.3 of its distance from the average (`BOARDS`), so the same pale board doesn't stand out in every copy, and its joints and grain are unchanged.

One copy covers a part's `TileSize` (8 units, about 2.2 m). Brick repeats its photo twice across a copy and Fabric eight times, so bricks and threads come out their real size.

| Files | Poly Haven set | Authors |
|---|---|---|
| `wood_*` | Oak Veneer 01 (https://polyhaven.com/a/oak_veneer_01) | Jenelle van Heerden |
| `wood_planks_*` | Wood Floor (https://polyhaven.com/a/wood_floor) | Dimitrios Savva |
| `marble_*` | Marble Rock 02 (https://polyhaven.com/a/marble_rock_02) | Amal Kumar |
| `concrete_*` | Brushed Concrete (https://polyhaven.com/a/brushed_concrete) | Dario Barresi, Dimitrios Savva |
| `brick_*` | Red Brick 03 (https://polyhaven.com/a/red_brick_03) | Rob Tuytel |
| `fabric_*` | Rough Linen (https://polyhaven.com/a/rough_linen) | colormass, Rico Cilliers |
| `sand_*` | Dense Sand (https://polyhaven.com/a/dense_sand) | Dimitrios Savva |

After changing a set, rerun `python3 scripts/asset-credits.py` and `cargo nextest run -p axcenity-scene surfaces`.
