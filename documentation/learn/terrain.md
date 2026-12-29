---
description: Sculpt, paint, generate and erode landscapes with the Terrain Studio, and paint grass, plants and trees.
icon: mountains
samples: [part, caves]
---

# Terrain tools

A **Terrain** object is a heightmap landscape: smooth hills and valleys, painted with layers of material and covered with painted foliage. You shape it with brushes in the **Terrain Studio**, and parts and characters walk and roll on it like any other ground.

## Open the Terrain Studio

On the **World** tab, **Terrain** opens the Terrain Studio: its tools are in the bar along the bottom of the Scene view, and the tool you hold shows its settings at the top of **Properties**. Press **Terrain** again to put it away. With a brush up, the left mouse button paints in the Scene, **[** and **]** make the brush smaller and bigger, and **Escape** puts it down. Hover a tool for its name, key and what it does.

The panel works in four numbered steps, in the order a landscape is made: **1 Land** to make a landscape and shape it with the brushes, **2 Ground** to paint grass, rock, sand and snow on it (**Paint by hand**, or **Paint automatically by slope and height**), **3 Plants** for grass and plants (**Plant a tree or bush** picks one from the Place panel, **Paint many plants** paints them with the Scatter brush; under **Plants already there**, **Select plants** lets you click one plant and move, change or delete it, and **Remove an area** lets you drag a box over plants and grass and press **Delete**, with ticks for what it takes; biomes and scatter rules are folded under **Plant automatically**), and **4 Water** for lakes, rivers and coasts in one place (under **Add water**: **Fill the low ground** makes a sea or a lake of all the ground below a level, **Paint a pond or lake** paints water at a level of its own, **Draw a river** digs one where you click, and **Shape a coast** turns the water's edge into a beach, a cliff or a quay; **Water already there** shows the level, with **Drain it** and **Remove all painted water**, and the water's look and physics are folded below; roads are in **Transport**). The steps and each step's tools are in the bar along the bottom of the Scene view; the panel shows the tool you're holding, with its settings. Picking a tool any way (the bar, its key or search) shows its step, and clicking another step puts the tool down and shows that step's own buttons.

## Make a landscape

In **1 Land**, pick **Generate** (on a flat terrain the panel has its own **Generate a landscape** button too). Pick a landscape by its picture: the shapes come first (Rolling Hills, Mountain Range, Island…), then whole worlds with a tree in the corner, which also bring their own ground, plants and water (when the panel is short, they're one row: scroll it sideways). The Scene view shows it straight away. Move **Hill height** (in units), **Hill size**, **Roughness** and **Valleys** (in percent) to change it, or press **New variation** for another one like it; the rest of the settings are under **More settings**, and the terrain's size under **Size, result and presets**. Then press **Use this landscape** (it's one undo step) or **Cancel**. If the terrain already has roads, plants or paint, **On the old ground** asks whether to **Keep** them on the new landscape or **Clear** them. Until you use the landscape or cancel it, the brushes wait, because they'd shape the ground you're about to replace.

## Tools

| Key | Tool | Does |
|---|---|---|
| **1** | Raise / Lower | Raise ground; hold **Shift** to lower |
| **2** | Smooth | Even out bumps |
| **3** | Flatten | Level to a height |
| **4** | Sculpt | Push and pull freely |
| **5** | Stamp | Press a shape into the ground |
| **6** | Noise | Add natural roughness |
| | Holes | Cut holes for cave mouths and tunnels; hold **Shift** to fill them |
| **7** | Paint | Paint a material layer |
| **8** | Auto Materials | Paint by height and slope rules: grass on flat ground, rock on cliffs |
| **9** | Generate | Make a whole landscape: pick one by its picture, then adjust it |
| **0** | Erosion | Weather the landscape with water and gravity |
| | Masks | Limit tools by height or slope |

Generate and Erosion run in the background with a progress bar and Cancel. A seed always gives the same landscape.

## Materials

A terrain is painted with **layers** (TerrainLayer objects inside it), each with its own textures and a rule for where it shows. Open a layer in the Terrain Studio and pick **Use texture set** to fill all its maps from a texture in your project, or **From Depot…** to download one.

## Foliage

Plants, props and models are painted onto the terrain with the **Scatter** pane: on the ribbon's **Models** group, pick **Scatter**. Turn on **Add from Assets** and click the props or models you want in the Assets panel; each becomes an item in the pane's palette, with its **Weight** (its share of the mix, shown as a percentage), **Size** (smallest and largest scale), **Collide** (solid, so parts rest on it, or only visual), **Shadow** (untick **Casts shadow** for grass, weeds and litter too small for their shadow to show: it saves time drawing shadows, and contact shadows still ground them), **Rotation** (how far each copy is turned at random), **Align to slope** and **Sink**. Set the brush's **Size**, **Density** (items per 100 square units) and **Spacing** (the least distance between items, so painting over the same ground fills gaps instead of piling up), press **Paint** and drag on the terrain. Hold **Shift** to erase the palette's items, or tick **Erase everything** to erase any painted foliage. Each stroke is one undo step. Palettes are saved in your project's `presets` folder as `.axscatter` files: make more with **New**, and switch between them with the dropdown. Painted plants sway in the World's **GlobalWind** and are drawn only near the camera (grass to about 120 units, trees to 800), so a large painted forest stays fast.

### Breaking up an even spread

Painting one mix everywhere looks like wallpaper. Open **Masks** under an item to say where the brush places more or less of it, then sweep a large brush over the whole area and let the masks do the sorting:

- **Noise** gathers the item into patches. Raise it toward 1 to empty the ground between them, set **Scale** to how wide a patch is, **Threshold** to how much ground stays bare, and **Contrast** to how sharp the patches' edges are. **Seed** moves the patches.
- **Slope** keeps it between two steepnesses, such as 0° to 15° for grass and 20° to 90° for rocks.
- **Height** keeps it between two heights. Tick it, then set the lowest and highest ground.
- **Moisture** looks at the shape of the ground: hollows (washes, ditches, the foot of a slope) count as wet, rises (ridges and knolls) as dry. Above 0 the item gathers in the wet, below 0 on the dry. **Reach** is how far round each spot it looks: set it to about half the width of your washes.

For a dry basin, give grass and bushes Moisture 1, so they crowd into the washes, and give dry scrub or rocks Moisture -1 with a little Noise, so they thin out onto the rises. Masks multiply, and an item with none is placed everywhere, as before.

### Ground clutter and stains

Props look pasted on when the ground round them is clean. Two things in the Scatter pane fix that:

- The polygon button beside **New** makes a **Ground Clutter** palette: gravel, pebbles and a few stones that lie to the slope and sink in a little. Paint it round a building's foot, under a vehicle and along a road's edge. For twigs or leaves, add your own models and give them **Align to slope** 1 and a little **Sink**.
- Under **Decals**, turn on **Add pictures from Assets** and click the stain, track or dirt pictures you want (images with a see-through background work best). Set each one's **Size**, **Opacity** and **Rotation** (0 keeps tracks running one way), press **Paint decals** and drag. Each stroke lays projected decals on the ground, in a "Scattered Decals" folder in the World, and is one undo step. **Shift**+drag takes them away. The brush follows the terrain even under a vehicle or a porch; tick **Land on parts** to lay them on top of parts instead.

Projected decals are for dressing a place, not for covering a map: the game draws only the nearest ones (none at Low quality, 128 within 150 units at Medium), so the brush stops when a place has as many as Medium draws, and says so in Output. For dirt that must show everywhere, paint a terrain layer.

## Scatter rules

Instead of painting by hand, a **scatter rule** (a ScatterRule object inside the terrain) covers the whole terrain for you. In the Terrain Studio's **3 Plants** step, open **Scatter Rules** and pick **Add rule**: the **Forest set** adds trees, undergrowth and grass tufts at once, or add one preset. Select a rule to set how far apart things stand, how many, the heights and slopes they grow on, the material layer they need, how much they gather into patches, and how far they keep from what rules above them placed. With a rule selected, click plants, props or models in the Assets panel to add or remove them. The layout follows the ground as you sculpt and paint, and the same seed gives the same layout every time. Rules keep off anchored parts standing on the ground (a house, a fence, a rock you placed) unless you turn **Avoid Parts** off, and **Align To Slope** and **Sink Depth** lean what they place with the hillside and sink it into the ground. Turn **Cast Shadow** off on a rule for small ground cover, as with painted items. It isn't saved: it's made again when the world opens. **Bake** turns what the rules placed into painted foliage, so you can brush and erase it by hand.

## Biomes

A **biome** (a Biome object inside the terrain) is an area such as a forest, a meadow or alpine turf, with its own ground material and its own scatter rules. In the Terrain Studio's **3 Plants** step, open **Biomes** and pick **Add biome**: each preset brings its ground layer and its rules. A biome covers ground by itself between its heights, below its steepest slope and between its driest and wettest ground, with soft, ragged edges; where biomes overlap, the lower one in the list wins. Select a biome and click **Paint this biome** to spread it by hand (Shift erases back to the automatic biomes). With a biome selected, **Add rule** adds the rule inside it, so it only places there.

## World presets

A **world preset** sets up a whole landscape at once: its shape, materials, biomes, scatter rules and water. In **1 Land**, pick **Generate** and pick one of the worlds' pictures (Temperate Forest, Alpine, Desert, Tropical Island, Tundra or Meadow); **Use this landscape** keeps the result, all as one undo step, and **Only the landscape** keeps your terrain's own materials and plants. Under **Size, result and presets**, **Use only the world's materials and plants** keeps your terrain's shape. To reuse your own setup, type a name there and click **Save as preset**: it's saved in the project's `presets` folder and shown with the others.

## Roads and parts into terrain

- A **SplineMesh** lays a road or fence along a spline, and **Flatten Terrain Along** levels the ground under it. See the **roads** sample.
- A **Terrain Path** (Insert › Terrain Path, into the selected spline) makes the spline a road on the terrain. Scatter rules keep off it straight away, wherever you drag its points. In its Properties, set its **Width**, the **Layer** to paint it with and how far it blends in (**Falloff**), then click **Apply to Terrain** to flatten and paint the ground under it. To keep the road from ending in a clean line, type a second layer's name (gravel or dust) into **Shoulder Layer**: Apply paints it from the road's edge out over the Falloff, so make the Falloff 8 units or more. **Edge Noise** makes that outer edge ragged (0 is even, 1 very ragged) and **Noise Scale** sets how long its bulges are. Apply also takes painted foliage off the road and thins it over **Clear Falloff** beside it, and scatter rules thin out over the same distance. **Route** lays the spline's points over the terrain from its first point to its last without climbing steeper than **Max Grade**, so the road winds round or up a hill. Both are one undo step each.
- **Combine › To Terrain** turns a selected part into ground: the terrain under it is raised to its top and painted.
- **Combine › Conform to Terrain** sets the selected parts or models down on the ground (or up out of it), and **Blend into Terrain** levels the ground under them to their bottom and paints it with the Terrain Studio's Paint layer, fading into the slope around. Each is one undo step.

## Caves and cliffs

A terrain is one surface, so it can't bend back over itself. To make a cave, cut a hole in it and build the cave from parts:

- Pick the **Holes** tool and paint over the spot: the ground there disappears, so you see, walk and fall through it. Hold **Shift** to fill it back in.
- Build the cave under the hole from parts: a floor, walls and a ceiling. Rock parts round the opening hide its edges, and scatter rules keep clear of them.
- Under **Scatter Rules**, **Add rule › Cliff Rocks** stands rock faces on every slope steeper than 38 degrees, and **Boulders** scatters rocks over gentler slopes. The **Alpine** world preset includes cliff rocks.

See the **caves** sample: walk into the hill.

## Buildings

- **Insert › Building** puts a building in front of the camera. Its box is its footprint: drag, turn and stretch it with the Move, Rotate and Scale handles, and it's built again as you go. Inserted into a selected spline, the spline's points are its corners instead, for L-shaped or angled buildings.
- In its Properties, set **Floors**, **Floor Height**, the **Roof Style** (Flat or Gable), **Window Chance** and the colors. Change the **Seed** for another arrangement of windows; the same seed always gives the same building. Name your own models in **Wall Model**, **Window Model**, **Door Model** and **Corner Model** to build with them instead of plain parts.
- Its parts aren't saved: they're made again from its settings. Click **Bake** to keep them as an ordinary Model you can edit by hand. Scatter rules keep trees out of it, and **Blend into Terrain** levels the ground under it. See the **buildings** sample.

## How it's saved

A terrain's data is a folder of images and JSON (`heights.png`, paint maps, `foliage.json` and `holes.png`) under `assets/terrain`, named by the Terrain's **DataFolder** property.
