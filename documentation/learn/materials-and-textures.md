---
description: Give parts a look with colors, built-in materials, PBR texture maps, material files, the Material tab and material graphs.
icon: palette
samples: [pbr, graphics, material-graph, surface-paint]
---

# Materials and textures

A part's look comes from four layers, each optional, from simplest to most flexible:

1. Its **Color**, **Material**, **Metalness**, **Roughness**, **Transparency** and **Emission** properties.
2. A **SurfaceAppearance** inside it: texture maps (color, normal, roughness, metalness, ambient occlusion, emission) and tiling.
3. A **material file** (`*.material.json`) named by its **MaterialVariant**: a reusable look many parts share.
4. A **surface shader** or **material graph** in that file, for looks the standard surface can't make.

## Color and built-in materials

Use the **Paint** tool (**V**) for color, or the **Material** tool (**N**) for a material. The built-in materials are Plastic, SmoothPlastic, Wood, WoodPlanks, Marble, Granite, Concrete, Slate, Brick, Fabric, Sand, Metal, Glass, Neon, Ice and Rubber. A material also sets how a part behaves in physics: Metal is heavy, Ice is slippery and Rubber is bouncy (see [Physics and collisions](physics.md)). **Neon** glows.

### The material dropper

The **Material** tool works like a paint dropper. Its panel shows a picture tile of every material you can use: **This project** (your own material files), **Built-in**, **Wall finishes**, **Roof coverings** and **Prototype grids** (grid textures in six color families, handy for blocking out a level). Type in the search box to find one; right-click a tile to add it to **Favorites**, and the ones you used last are under **Recent**.

1. Click a tile to load the dropper.
2. Move the mouse over the scene: the part a click would change is outlined, and the words by the mouse say what it would do.
3. Click a part to give it the material. Each click is one undo step.

- **Whole object** (the default) covers the whole part, or every selected part when you click one of them. **Apply to the selection** does the same without clicking.
- **One face** covers only the side you click. It's kept as a layer of the part's **Surface Paint** (see below), so it moves with the part. A model (MeshPart) has no separate faces, so One face covers the whole model and says so.
- On a **floor plan**, Whole object gives the plan the material, as the plan makes its parts again: a floor goes to its room, a wall to the plan's walls, a stair or roof to its own. One face covers one side of one wall, and the plan keeps it when it makes the wall again.
- **Alt+click** (or **Pick up**, then a click) takes the material under the mouse into the dropper.
- **Add your own…** brings in pictures or material files from your computer. A picture becomes a material by itself; pictures named like `Brick_Color`, `Brick_Normal` and `Brick_Roughness` become one material with all three maps. **From maps…** makes one from images you choose one by one.

A wall finish, roof covering or prototype grid copies its pictures and material file into your project the first time you use it, so the project stays self-contained. You can drag a tile of your own materials straight onto a part too.

## Texture maps

Axcenity draws physically based materials (metallic-roughness PBR). A model's own materials and maps come with it when you import it. For a part, insert a **SurfaceAppearance** into it and set its maps in Properties, or drag a texture set from the Assets panel onto the part. Texture files can be PNG, JPEG, TGA or BMP.

Maps are recognised by their file names too (`_BaseColor`, `_Normal`, `_Roughness`, `_ORM` and so on), including channel-packed maps where one image holds several. The editor **cooks** each texture into a compressed copy (BC7, or BC5 for normal maps) with mipmaps the first time it's used, stored per computer in `.axcenity/imported`, so large textures load quickly and use less video memory.

## Material files and the Material tab

- **Save as Material** in a part's Explorer menu saves its look as `assets/materials/<name>.material.json`. Drag a material from the Assets panel onto parts to use it.
- The Material tool's **This project** tiles are your project's materials; **Add your own…** makes one from pictures or loads a material file from anywhere (its images come too).
- **Edit material** (a material's right-click menu in Assets) opens the **Material** tab: every value and map, a live preview, presets, and **Builds on**, which makes a material a variant of another so it only stores what differs.
- The Depot can download free textures from ambientCG and Poly Haven straight into the project, with their license recorded. See [Assets: import and manage](assets.md).

## Shading models and special materials

A material file can choose its shading: **Standard**, **Unlit** (flat color, no lighting) or **Toon** (banded light), add an **outline**, be **translucent** like leaves, or be **water**. The **toon**, **outlines** and **water** samples show each.

## Shaders and material graphs

> **For advanced users.** In the Material tab, **Add shader** gives a material a surface shader written in WGSL, checked as you type with errors shown on their line. The tab's **Graph** view builds the same thing from nodes instead, with no code, and the editor turns the graph into a shader. Both run in built games. The **shader** and **material-graph** samples each have one.

## Decals

A **Decal** inside a part projects an image onto whatever surfaces its box covers, such as a sign or a stain, without changing those surfaces' materials. See the **decals** sample. To brush many stains or tracks onto the ground at once, use the Scatter pane's **Paint decals** ([Terrain](terrain.md#ground-clutter-and-stains)).

## Painting materials onto surfaces

**Paint Surfaces** brushes other materials onto walls, parts and models right in the Scene view, blended over their own look with soft edges: brick showing through plaster, moss along the foot of a wall, a worn path of concrete.

1. Select the parts, floor plan walls or models to paint. The brush paints only what's selected, so a wall in front of them doesn't get in the way.
2. Click **Paint Surfaces** in the Create tab's **Build** group. Its settings appear in Properties.
3. Pick a layer to paint with: click **+ Layer** and choose a material, or a layer already there. **Own look** is the part's own material.
4. Drag over the surface. A ring shows the brush's size, and the inner ring where its soft edge starts.
5. Hold **Shift** while you drag to paint the own look back, which rubs paint off.
6. Press **Escape** to put the brush down.

**Size** (or the **[** and **]** keys) sets how wide the brush is, **Strength** how quickly paint builds up, and **Softness** how gently its edge fades. **Fill with** covers the selection with the layer, and **Take off** removes it. Each stroke is one undo step. **Stroke** picks how dabs are laid, as in Model Studio: **Freehand** follows the mouse, **Spray** scatters dabs round it, and **Line** paints a straight line from where you press to where you let go. Turn on **Steady** for smooth lines: the brush trails the mouse on a string.

Paint is kept in a **SurfacePaint** inside the part, with one **PaintLayer** for each material. Change a layer's Material, Color or texture in Properties and everywhere it's painted changes with it. Paint stays the same size when the part is resized, so it doesn't stretch.

On a floor plan, paint a wall and it stays when the walls are remade or baked. A room's **Paint Walls** color lies underneath anything brushed on. A **Weathering** ages each painted layer by its own material, so moss grows thickest on painted brick and rust shows only on painted metal. Scripts can paint too, with `SurfacePaint:PaintAt`, `Fill` and `Clear`. The **surface-paint** sample has a painted wall and a house, and a script that grows moss.
