---
description: Add boulders, rocks, stones, pebbles, sticks, branches and logs made for a forest, desert, snow, riverbed, mountain or volcanic world, scatter them on terrain, and switch a whole scene to another environment.
icon: mountains
---

# Rocks and wood

Axcenity makes natural debris for you: boulders, rocks, stones, pebbles, flat slabs, rocky outcrops, sticks, branches and fallen logs. Each piece is made from a small recipe, with its own textures from photographed stone and bark, so it looks real up close. It also comes with simpler copies for far away, so a ground covered in thousands of stones stays fast. You never have to make levels of detail yourself.

## Pick an environment

Every piece is made for one of six environments:

- **Forest**: grey granite with moss on top; dark, damp wood.
- **Desert**: layered sandstone dusted with sand; sun-bleached dry wood.
- **Snow**: grey granite under a soft cap of snow; dark wet wood.
- **Riverbed**: smooth, water-worn stones; pale driftwood.
- **Mountain**: grey rock spotted with lichen; weathered pine.
- **Volcanic**: dark, pitted basalt with grey ash; charred wood.

The environment changes the stone and bark, what settles on top and how worn the shapes are.

## Add one piece

1. On the **World** ribbon tab, click **Nature** ▸ **Rocks and wood**.
2. Under **Made for**, pick the environment. Before you pick one, it's the one most of your scene's rocks are in (or Forest).
3. Click a kind: **Boulder**, **Rock**, **Stone**, **Pebble**, **Slab**, **Outcrop**, **Stick**, **Branch** or **Log**.

The piece appears in front of the camera, resting on the ground, as an anchored MeshPart. Move, turn and scale it like any part. Each time you add the same kind, you get the next of four different pieces, so two boulders side by side never look the same.

The first time, Axcenity writes the piece's files into your project's `assets/debris/` folder: its recipe (`ForestBoulder.axdebris`), its model (`ForestBoulder.glb`) and three textures. The files are your project's own, so they're packed and shipped with your game like any model.

## Cover the ground

For a natural floor of many small things, use a scatter palette:

1. Click **Nature** ▸ **Rocks and wood** ▸ **Scatter palette for…** (or the mountain button beside **New** in the **Scatter** pane).
2. The **Scatter** pane opens with a new palette, such as "Forest Rocks and Wood": pebbles, stones and sticks, a few rocks and a branch, and the odd boulder, each lying with the slope.
3. Press **Paint** and drag over your terrain. Hold **Shift** to erase.

Change any item's **Weight** or **Size** in the pane to make your own mix. See [Terrain tools](terrain.md) for more on the Scatter pane.

## Switch the whole scene to another environment

Made a forest level and want a snowy version? Click **Nature** ▸ **Rocks and wood**, pick **Snow** under **Made for**, then click **Switch all to Snow**.

Every rock and stick in your scene changes to the same piece made for snow: the parts you placed, the ones painted on the terrain, the ones scatter rules place, and the items in your scatter palettes. Shapes, sizes and positions stay as they were. It's one step, so **Undo** puts everything back.

## Good to know

- One unit is 0.35 m. A boulder starts 5 units across, a rock 2, a stone 0.7 and a pebble 0.25.
- A recipe is a plain text file. If you change its `size` or `seed` by hand, the model is made again the next time you insert that piece.
- A Debris Studio, to shape a piece with sliders and a live preview like the Tree Studio, is coming next.
