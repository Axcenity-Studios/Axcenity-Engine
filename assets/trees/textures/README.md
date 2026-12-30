# Tree textures

The bark and leaf maps the Tree Studio's looks and the built-in species use (`crates/procedural/src/tree/looks.rs`). Every map is baked by `bake.py` from ambientCG's CC0 1.0 Universal 4K sets (see `LICENSE.txt`; credit isn't required, but appreciated):

```
python3 assets/trees/textures/bake.py <folder holding the <Set>_4K-JPG folders>
```

Each set has three maps: a colour map (sRGB; the leaves' PNG carries the cut-out in its alpha), an OpenGL normal map, and an ORM map in glTF's packing (red ambient occlusion, green roughness, blue metalness 0), which the tree's model links as both its occlusion and its metal-roughness map.

Colours are calibrated to measured albedo rather than the scans' exposure: real bark is about sRGB 60 to 120, and a summer leaf averages about sRGB 80, 96, 40 (the colour the reference photographs in the project's `Trees/Tree References` show), far darker and yellower than a backlit scan. That is most of what made the old trees look vivid and cartoony.

## Bark (2048 texels across)

| Files | Set | Notes |
|---|---|---|
| `bark_oak_*` | Bark001 (https://ambientcg.com/a/Bark001) | 2048 × 4096. Deep grey plates. No AO map in the set: the occlusion is worked out from its height map |
| `bark_pine_*` | Bark014 (https://ambientcg.com/a/Bark014) | Red-brown plates |
| `bark_birch_*` | Bark013 (https://ambientcg.com/a/Bark013) | Made pale and grey, for a birch, with a silver birch's short dark horizontal dashes and a few ragged dark patches drawn on (`birch_marks`, tiling) |
| `bark_mossy_*` | Bark016 (https://ambientcg.com/a/Bark016) | Brown with moss |
| `bark_smooth_*` | Bark003 (https://ambientcg.com/a/Bark003) | Pale, smooth |

The normal maps are steepened (about twice, except Bark003's) so the bark's relief reads up close.

Every bark is evened out in all three maps (`BARK_EVEN` in `bake.py`, with `scripts/tile_evening.py`): tiled up a trunk, the scans' darker patches, and Bark003's few broad curved ridges, came back in every copy. The light and dark (and tilt, and occlusion) broader than 64 texels keep about a third of their strength (Bark003's broader than 24 a quarter), and the finer detail's contrast is drawn toward its average, the oak's least so its deep fissures stay. `bake.py <folder> bark` remakes only the bark maps.

## Leaf sprays (2048 × 2048, eight cells: four across, two down)

A card is a twig with its leaves at their real size, not one leaf: a crown made of them has the fine, many-leaved texture a real one has. Each cell holds one spray, its stem's foot at the bottom middle (`textures::spray_cells`). Each leaf is turned and tilted in 3D as it's drawn, so its normals lean as a real spray's do, and leaves darken the ones under them (the ORM's red).

| Files | Made from | Look |
|---|---|---|
| `leaves_broad_sprays*` | LeafSet024 (https://ambientcg.com/a/LeafSet024) | Broad green leaves (beech-like) on twigs; `_paint.png` is it in greys, for any colour |
| `leaves_small_sprays*` | LeafSet024 | Smaller, lighter leaves on finer twigs (birch, poplar, shrubs); `_paint.png` in greys |
| `leaves_oak_shoots*` | LeafSet016 (https://ambientcg.com/a/LeafSet016) | An English oak's 60 cm shoot on each card: about 25 lobed leaves at their real 7 to 12 cm on short stalks, crowded toward the tips of a stout twig and three side shoots, lighter toward each tip; `_paint.png` in greys |
| `leaves_birch_shoots*` | LeafSet014 (https://ambientcg.com/a/LeafSet014) | A birch's 50 cm hanging shoot on each card: about 25 small, pointed, double-toothed leaves at their real 3 to 7 cm on short stalks along a fine dark twig and two side shoots, the twig showing between them, lighter toward each tip; `_paint.png` in greys |
| `leaves_maple_sprays*` | LeafSet027 (https://ambientcg.com/a/LeafSet027) | Five-lobed maple leaves, five to seven on long stalks along a short twig, big enough on the card (about a quarter of its height) that the lobes still read 10 m off; the autumn scans taken to grey and painted summer green; `_paint.png` in greys |
| `leaves_shrub_shoots*` | LeafSet024 (https://ambientcg.com/a/LeafSet024) | A shrub's 20 to 30 cm shoot on each card: 8 to 14 pairs of small oval leaves opposite each other along a thin stem, smaller and a lighter, yellower green toward its tip (`bake.py` `paired_shoot`); `_paint.png` in greys |
| `leaves_willow_sprays*` | LeafSet024, narrowed | Long narrow grey-green leaves; `_paint.png` in greys |
| `leaves_autumn_sprays*` | LeafSet030 (https://ambientcg.com/a/LeafSet030) | Dry oak leaves, rust to gold |
| `needles_pine*` | Drawn in 3D | Scots pine shoots: a shoot with three or four side shoots (top row) or two (bottom row), each a bottle brush of close-set short needles (6 to 7 cm on a card about 40 cm high), fanned round a twig on the tree; `_paint.png` in greys |
| `needles_pine_long*` | Drawn in 3D | White pine shoots: a straight shoot (three fifths of the card) with 16 wide-set bundles of three long, thin, straight needles (about two fifths of the card) and a tip tuft, sky between them down to the shoot, so the smaller copies keep a spiky shoot with fine tips instead of a solid wedge; `_paint.png` in greys |
| `needles_spruce*` | Drawn | Flat branching spruce sprays of short needles, the last fifth of each shoot a lighter new-growth green; `_paint.png` in greys |

Most of a cell is clear. `card_outlines.py` reads each picture's alpha and writes `crates/procedural/src/tree/outlines.rs`: for each cell, four corners round its leaves, which the generator makes the card instead of the whole cell. Run it again after `bake.py` makes a picture again.

The editor embeds them (`crates/editor/src/app/trees.rs`) and writes them to a project's `assets/trees/textures/` beside the first tree's recipe; the recipe's `texture`, `normal_map` and `orm_map` name them relative to its own folder, so a recipe can point at a project's own maps instead.
