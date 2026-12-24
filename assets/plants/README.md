# Ground plants

The small plants and ground cover the Terrain Studio's biomes scatter (`crates/editor/src/terrain_studio/scatter.rs`, the biomes in `biomes.rs`). The editor embeds them (`crates/editor/src/app/terrain/plants.rs`) and writes one into a project's `assets/plants/` when a scatter rule names it and the file isn't there; a project's own copy is kept.

`bake.py` builds every model in Blender (5.3, as the `bpy` Python module) from CC0 photographs (the twigs' bark, the bilberry's leaves, the spruce's needles and the cones' bark from `assets/trees/textures`), so each is our own layout of their fronds, leaves and moss:

```
pip install bpy pillow
python3 -I assets/plants/bake.py --fetch <empty download folder> [model ...]
```

Names after the folder (`Fern`, `Duckweed`…) write only those models.

Each is one glTF binary with its maps inside (a PNG colour map with the cut-out in its alpha, glTF `MASK`; an OpenGL normal map; an ORM map), at real size in engine units (1 unit = 0.35 m), Y up, its foot at the origin. Colours are graded in linear light to a shaded plant's measured albedo (a fern about sRGB 62, 82, 36), far darker than a backlit scan. Each has two simpler copies, `<Name>_LOD1` and `<Name>_LOD2`, with fewer cards; the engine makes its far cards copy from the last ([docs/rendering/models.md](../../docs/rendering/models.md)).

| File | What | Size | Triangles (full, LOD1, LOD2) | Made from |
|---|---|---|---|---|
| `Fern.glb` | A fern's crown of 24 arching fronds, inner ones shorter and more upright; each frond arched across, its leaflets falling away from the midrib; four of the five frond pictures tinted (one yellowing, two deeper green, one turning, `FROND_LOOKS`), patchy within each frond, all darker towards their foot | 0.8 m fronds | 1,536, 384, 192 | Poly Haven [Fern 02](https://polyhaven.com/a/fern_02)'s frond photographs (Rob Tuytel, Rico Cilliers) |
| `FernSmall.glb` | A young fern, 16 fronds | 0.45 m fronds | 1,024, 256, 96 | the same |
| `WoodSorrel.glb` | A clump of 11 wood sorrel plants, some in flower | 22 cm across | 1,836, 491, 282 | Poly Haven [Shrub Sorrel 01](https://polyhaven.com/a/shrub_sorrel_01) (Rico Cilliers) |
| `OakSeedling.glb` | A thin oak stem with six young leaves on its top half | 22 cm tall | 64, 44, 28 | ambientCG [LeafSet016](https://ambientcg.com/a/LeafSet016) (young oak leaves) |
| `LeafLitter.glb` | A blanket of 220 overlapping fallen oak leaves, thickest in its middle: damp dark ones underneath, drier pale ones on top; a quarter flat, the rest curled at their ends and rolled up at their edges; lower and flatter at the rim so it fades into the soil | 0.9 m across | 2,184, 1,088, 512 | ambientCG [LeafSet012](https://ambientcg.com/a/LeafSet012) (dry oak leaves), in four looks: dry pale tan-ochre (about 15% of the leaves, on top), orange-brown, older brown and dark damp leaves |
| `LeafLitterWide.glb` | A wider, even blanket of 420 | 1.8 m across | 4,176, 2,080, 1,064 | the same |
| `MossPatch.glb` | A cushion of moss lifted into hummocks 1 to 4 cm high, in patches of olive and darker green (darker since the 2026-12-24 engine shots, where it read lime), its rim cut out by a noise-edged shape and sunk into the ground; a second shell 6 mm above shows scattered moss tips (material `MossTips`), which gives it its velvet and softens the rim | 0.7 m across | 1,936, 400, 64 | ambientCG [Moss002](https://ambientcg.com/a/Moss002) |
| `MossPatchLarge.glb` | A larger cushion of another shape | 1.2 m across | 1,936, 400, 64 | the same |
| `Twigs.glb` | Seven fallen twigs, crooked, knobbly and a little out of round, 1 to 2 cm thick, forked once or twice with a snapped stub or two, their ends pressed into the soil; the bark is soil-dark underneath and has a film of moss on top | 0.8 m across | 1,344, 368, 84 | ambientCG [Bark016](https://ambientcg.com/a/Bark016) (the tree textures' `bark_mossy` maps), graded to weathered grey-brown |
| `SedgeTuft.glb` | A tuft of 40 narrow, arching sedge blades, fresh green | 0.55 m | 800, 240, 56 | Poly Haven [Grass Medium 02](https://polyhaven.com/a/grass_medium_02) (Rico Cilliers)'s blade photographs, regraded |
| `DuneGrass.glb` | A soft, round tuft of 64 fine dry, tan blades fountaining out every way, the outer ones arching to the sand | 0.36 m | 1280, 384, 88 | the same, from its dry blades |
| `DuneScrub.glb` | A small, round, dry desert bush drawn out to 400 units (`axcenity_draw_distance`), so a few dot the far dunes: 120 short dry brown-olive blades domed over a wide foot, its far levels' blades wider so it still reads as a bush a few pixels across | 0.28 m | 4,800, 1,440, 320 | the same, from its dry and green blades mixed (`scrubblades`) |
| `Cattails.glb` | A stand of 18 tall stiff leaves round three stalks, each with a warm brown seed head and a thin spike | 1.6 m | 558, 246, 60 | the same blades, drawn long; the seed heads are drawn by bake.py |
| `Duckweed.glb` | Five floating mats of tiny round fronds, thinning out over their outer third into loose fronds so no mat ends in a line, wet but not glassy (roughness 0.6); the Swamp's rule floats them on its pools | 1.2 m across | 40, 16, 8 | drawn by bake.py |
| `PineCones.glb` | Seven fallen pine cones, open and egg-shaped, 8 to 12 cm long: thick, wedge-shaped woody scales on the golden angle standing well out from the core, the middle ones widest; most on their sides at every turn, some propped up at one end | 0.35 m across | 3,300, 1,140, 350 | ambientCG [Bark014](https://ambientcg.com/a/Bark014) (the tree textures' `bark_pine` maps), graded to a cone's brown |
| `Bilberry.glb` | A low bilberry shrub of 26 leafy sprays | 0.38 m | 208, 104, 72 | ambientCG [LeafSet024](https://ambientcg.com/a/LeafSet024) (the tree textures' `leaves_small_sprays`), regraded to a fresher green |
| `SpruceSeedling.glb` | A young spruce: a thin leader with whorls of needle sprays, longest at the bottom | 0.45 m | 476, 224, 92 | the tree textures' `needles_spruce` sprays (drawn by their script), with a duller roughness, on the twigs' bark |
| `MossDrift.glb` | A long, lobed drift of moss, twice as long as wide, its solid middle lifted into hummocks and its outer part breaking up into tufts and specks that lie low, with the cushions' tips shell (`MossDriftTips`); turned every way and overlapping, drifts make an irregular carpet with no round edge | 1.6 m long | 968, 200, 32 | ambientCG [Moss002](https://ambientcg.com/a/Moss002) |
| `NeedleCarpet.glb` | 80 overlapping cards of drawn fallen pine needles (russet, ochre tan, grey-brown, bleached, a few greenish; lighter than the needle ground and each outlined darker, so they read one by one), lying a few millimetres to two centimetres up, gathered to the middle and thinning out, so patches merge into a deep, loose needle layer | 1.4 m across | 160, 80, 32 | drawn by bake.py |
| `BarkChips.glb` | Nine flakes of pine bark, curled plates 8 to 26 cm long with broken, tapering outlines, the outer bark up (a tenth face down, showing the duller red-brown inner side), their edges the inner bark's colour | 1.1 m across | 1,224, 396, 108 | ambientCG [Bark014](https://ambientcg.com/a/Bark014) (the tree textures' `bark_pine` maps), outer and inner bark graded apart |

How they move and change through the year comes from their materials' glTF `extras` ([docs/rendering/wind.md](../../docs/rendering/wind.md), [docs/rendering/seasons.md](../../docs/rendering/seasons.md)):

- The fern, sorrel and seedling leaves sway from the plant's foot (`axcenity_sway` 0.45 to 0.7) and shiver a little (`axcenity_flutter` 0.03 to 0.05), let light through (`axcenity_translucency` 0.45 to 0.5) and are deciduous low plants, so they dry toward straw in late summer and autumn, as bracken does. Snow lies on them as on other low plants' leaves.
- The sedge, dune grass, cattail leaves and bilberry sway and shiver like grass (`axcenity_sway` 0.4 to 0.6, `axcenity_flutter` 0.08 to 0.15) and turn with the seasons like other low leaves; the dune grass starts dry, so autumn takes it to straw. The spruce seedling sways (0.3) but is `axcenity_evergreen`, so it stays green and holds snow like a conifer.
- The fallen leaves, moss, needles, bark chips, twigs, pine cones and duckweed don't sway or turn: their materials (`Litter`, `Moss`, `MossTips`, `MossDrift`, `MossDriftTips`, `Needles`, `BarkChip`, `Twig`, `PineCone`, `Duckweed`) have no leaf keys and no leaf name, so autumn doesn't brown them again and they keep their snow like the ground.

Every source is CC0 1.0 Universal (see `LICENSE.txt`); the credits are in the repository's `NOTICE` (`scripts/asset-credits.py`, `PLANT_MODELS`).
