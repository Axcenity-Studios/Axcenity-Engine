# Ground plants

The small plants and ground cover the Terrain Studio's biomes scatter (`crates/editor/src/terrain_studio/scatter.rs`, the Deciduous Forest biome in `biomes.rs`). The editor embeds them (`crates/editor/src/app/terrain/plants.rs`) and writes one into a project's `assets/plants/` when a scatter rule names it and the file isn't there; a project's own copy is kept.

`bake.py` builds every model in Blender (5.3, as the `bpy` Python module) from CC0 photographs (the twigs' bark from `assets/trees/textures`), so each is our own layout of their fronds, leaves and moss:

```
pip install bpy pillow
python3 -I assets/plants/bake.py --fetch <empty download folder>
```

Each is one glTF binary with its maps inside (a PNG colour map with the cut-out in its alpha, glTF `MASK`; an OpenGL normal map; an ORM map), at real size in engine units (1 unit = 0.35 m), Y up, its foot at the origin. Colours are graded in linear light to a shaded plant's measured albedo (a fern about sRGB 70, 92, 38), far darker than a backlit scan. Each has two simpler copies, `<Name>_LOD1` and `<Name>_LOD2`, with fewer cards; the engine makes its far cards copy from the last ([docs/rendering/models.md](../../docs/rendering/models.md)).

| File | What | Size | Triangles (full, LOD1, LOD2) | Made from |
|---|---|---|---|---|
| `Fern.glb` | A fern's crown of 24 arching fronds, inner ones shorter and more upright | 0.8 m fronds | 768, 192, 96 | Poly Haven [Fern 02](https://polyhaven.com/a/fern_02)'s frond photographs (Rob Tuytel, Rico Cilliers) |
| `FernSmall.glb` | A young fern, 16 fronds | 0.45 m fronds | 512, 128, 48 | the same |
| `WoodSorrel.glb` | A clump of 11 wood sorrel plants, some in flower | 22 cm across | 1,836, 491, 282 | Poly Haven [Shrub Sorrel 01](https://polyhaven.com/a/shrub_sorrel_01) (Rico Cilliers) |
| `OakSeedling.glb` | A thin oak stem with six young leaves on its top half | 22 cm tall | 64, 44, 28 | ambientCG [LeafSet016](https://ambientcg.com/a/LeafSet016) (young oak leaves) |
| `LeafLitter.glb` | A blanket of 220 overlapping fallen oak leaves, thickest in its middle: damp dark ones underneath, drier pale ones on top; a quarter flat, the rest curled at their ends and rolled up at their edges; lower and flatter at the rim so it fades into the soil | 0.9 m across | 2,184, 1,088, 512 | ambientCG [LeafSet012](https://ambientcg.com/a/LeafSet012) (dry oak leaves), in four looks: dry pale tan-ochre (about 15% of the leaves, on top), orange-brown, older brown and dark damp leaves |
| `LeafLitterWide.glb` | A wider, even blanket of 420 | 1.8 m across | 4,176, 2,080, 1,064 | the same |
| `MossPatch.glb` | A cushion of moss lifted into hummocks 1 to 4 cm high, in patches of brighter and darker green, its rim cut out by a noise-edged shape and sunk into the ground; a second shell 6 mm above shows scattered moss tips (material `MossTips`), which gives it its velvet and softens the rim | 0.7 m across | 1,936, 400, 64 | ambientCG [Moss002](https://ambientcg.com/a/Moss002) |
| `MossPatchLarge.glb` | A larger cushion of another shape | 1.2 m across | 1,936, 400, 64 | the same |
| `Twigs.glb` | Seven fallen twigs, crooked, knobbly and a little out of round, 1 to 2 cm thick, forked once or twice with a snapped stub or two, their ends pressed into the soil; the bark is soil-dark underneath and has a film of moss on top | 0.8 m across | 1,344, 368, 84 | ambientCG [Bark016](https://ambientcg.com/a/Bark016) (the tree textures' `bark_mossy` maps), graded to weathered grey-brown |

How they move and change through the year comes from their materials' glTF `extras` ([docs/rendering/wind.md](../../docs/rendering/wind.md), [docs/rendering/seasons.md](../../docs/rendering/seasons.md)):

- The fern, sorrel and seedling leaves sway from the plant's foot (`axcenity_sway` 0.45 to 0.7) and shiver a little (`axcenity_flutter` 0.03 to 0.05), let light through (`axcenity_translucency` 0.45 to 0.5) and are deciduous low plants, so they dry toward straw in late summer and autumn, as bracken does. Snow lies on them as on other low plants' leaves.
- The fallen leaves, moss and twigs don't sway or turn: their materials (`Litter`, `Moss`, `MossTips`, `Twig`) have no leaf keys and no leaf name, so autumn doesn't brown them again and they keep their snow like the ground.

Every source is CC0 1.0 Universal (see `LICENSE.txt`); the credits are in the repository's `NOTICE` (`scripts/asset-credits.py`, `PLANT_MODELS`).
