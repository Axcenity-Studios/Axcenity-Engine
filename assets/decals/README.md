# Wear decals

The built-in wear decals: projected decals for roads, pavements and paths, each with a colour picture, a normal map, a roughness map and a height map (`docs/rendering/decals.md`). The editor embeds them (`crates/editor/src/app/wear_decals.rs`) and writes a decal's four files into the project's `assets/decals/` the first time it's inserted from **Insert ▸ Decals** or painted with the **Road Wear** scatter palette; a file already there is kept. What each one is, its real size and how it lies is `crates/procedural/src/wear_decals.rs` (the road tool places them from there too).

`bake.py` makes every file from seeded noise (the shapes: cracks, the patch, the paint's wear, the tracks, the stain, how gravel and leaves thin out from a curb, the trail's edges) and Poly Haven's CC0 2K scans (the materials in them). The output is the same every run:

```
python3 -I assets/decals/bake.py --fetch <empty download folder>
```

Each decal has four files:

- `<Name>_color.png`: the colour (sRGB) and, in alpha, where the decal shows (`Texture`).
- `<Name>_normal.jpg`: the OpenGL normal map, green up the picture (`NormalMap`).
- `<Name>_roughness.jpg`: roughness in grey, 0 mirror-smooth to 1 matte (`RoughnessMap`).
- `<Name>_height.jpg`: height in grey, white at the surface and black the deepest (`HeightMap`; how deep black is, is the decal's `Depth`).

| Files | Picture | Real size | Made from (Poly Haven, CC0 1.0) |
|---|---|---|---|
| `AsphaltCracks_*` | Alligator cracking with long cracks through it, raveled edges and grime | 3 × 3 m | Asphalt 04 (https://polyhaven.com/a/asphalt_04), Jenelle van Heerden, Sergej Majboroda |
| `ConcreteCracks_*` | Cracks across a concrete slab, chipped at the edges, with grit in them | 3 × 3 m | Concrete Floor Worn 001 (https://polyhaven.com/a/concrete_floor_worn_001), Dimitrios Savva, Rico Cilliers; Concrete Debris (https://polyhaven.com/a/concrete_debris), Amal Kumar |
| `PatchedPothole_*` | A tarred gravel patch with a smaller open pothole beside it | 1.6 × 1.2 m | Asphalt 04; Tarred Gravel (https://polyhaven.com/a/tarred_gravel), Dimitrios Savva |
| `WornLanePaint_*` | A worn white lane line, 12.5 cm wide (the yellow line is the same maps, tinted) | 3 × 0.375 m | Clean Asphalt (https://polyhaven.com/a/clean_asphalt), Dimitrios Savva |
| `TireMarks_*` | Two tyres' skid marks, 1.55 m apart | 4 × 2 m | drawn from noise alone |
| `OilStain_*` | An oil stain, glossy in the middle, with drops round it | 1.2 × 1.2 m | drawn from noise alone |
| `CurbGravel_*` | Grit and small stones heaped against a curb (picture's top edge) | 3 × 0.75 m | Concrete Debris |
| `CurbLeaves_*` | Dry leaves and dirt against a curb (picture's top edge) | 3 × 0.75 m | Dirt (https://polyhaven.com/a/dirt), Charlotte Baglioni; Dry Decay Leaves (https://polyhaven.com/a/dry_decay_leaves), Amal Kumar |
| `DirtTrail_*` | A worn dirt trail, sunk in the middle, with grass-edge dust | 4 × 2 m | Brown Mud 02 (https://polyhaven.com/a/brown_mud_02), Rob Tuytel; Dirt |

The scans are CC0 (see `LICENSE.txt`; credit isn't required, but appreciated, and `NOTICE` gives it through `scripts/asset-credits.py`). Only the baked decals are in the repository, never the scans.
