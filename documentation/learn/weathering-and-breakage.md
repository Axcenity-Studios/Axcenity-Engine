---
description: Make a building look old (moss, damp, rust, peeling paint, grime, icicles) and let its windows, doors and railings break in Play.
icon: cube
samples: [abandoned-house, floor-plans, destruction]
---

# Old and breakable buildings

A new building looks clean and stands for ever. This page shows how to age one so it looks lived-in or abandoned, and how to let its glass, doors and railings break when something hits them. Open the **abandoned-house** sample to see all of it at once: press **Play** and, after a few seconds, a blast in front of the house shatters the front windows and knocks the door off its hinges.

## Age a building with Weathering

A **Weathering** object ages everything inside whatever holds it. Nothing is painted on: the look is worked out from where each surface is, so it follows the building when you move or resize it.

1. In the **Explorer**, right-click the building's Model or Folder (or a single part) and choose **Insert > Weathering**. For a Floor Plan, right-click it and choose **Insert > All Objects > Weathering**. To age the whole world, insert it in **Lighting** instead.
2. Select the Weathering and set its **Age** in **Properties**. 0 is brand new and 1 is very old. Most of the look only starts as Age climbs, so try 0.5 first and then 0.9.
3. Turn each kind of wear up or down to taste.

The kinds of wear:

- **Moss** grows on surfaces that face up and near the ground, most in sheltered hollows. Brick, concrete and stone take the most, and metal hardly any.
- **Damp** darkens walls from the ground up to **DampHeight**.
- **Rust** spreads on metal: railings, hinges and handles.
- **PeelingPaint** flakes the paint off painted parts (Plastic shows plaster under it, Wood shows grey wood).
- **Grime** streaks down walls from their tops, splashes up from the ground and settles in corners and under ledges.

A Weathering inside a model counts for that model, and one higher up counts for everything below it that has no Weathering of its own. Untick **Enabled** to see the building new again.

With a **Climate** in Lighting (and **FollowsClimate** on), a wet, mild climate grows more moss, damp and rust than a dry one.

## Snow and icicles

Snow on roofs and ledges comes from Lighting's **Weather** (**Precipitation** Snow, or **SnowCover** for snow already lying). Set the Weather's **Icicles** (0 to 1) to hang icicles from the edges of snowy roofs. A Climate grows them on frosty, sunny days and melts them in a thaw, when they drip. Icicles only hang from an edge with a clear drop under it, so a roof that overhangs its walls gets them and a flat ledge doesn't.

## Make a floor plan breakable

A house drawn with the **Floor Plan** tools (**Home > Architecture**) can break in Play:

1. Select the Floor Plan (or anything in it).
2. In **Properties**, tick **Breakable**.
3. Press **Play** and hit the house with something heavy: a car, a thrown crate, or `world:Blast()` from a script.

What breaks:

- **Glass** in windows and doors shatters.
- **Doors** come off their hinges whole: each leaf, with its panels, handle and hinges, falls as one.
- **Railings** on stairs and balconies snap into a few pieces.

Walls, floors and roofs stay standing. Whatever breaks stays broken for every player until Play stops. If a Weathering with a high Age covers the house, its wooden doors and railings are weaker and give way to a smaller push.

```lua
-- A ServerScript: a blast in front of the house, 4 seconds into Play.
task.wait(4)
local house = world.House
world:Blast(house.Position + Vector3.new(12, 3, -2), 9, 6000)
```

## Baking a breakable house

**Bake** and **Bake as Meshes** (in the Floor Plan's Properties) turn the plan into ordinary parts or a few meshes. A breakable plan stays breakable after either bake. Its glass, doors and railings stay as separate parts, and their pieces are saved in the project's `assets/models` folder, so save the project before you bake. Bake as Meshes still merges the walls and floors, so the house stays fast to draw.

> **Known limits.** Breakable is off by default, and it covers glass, doors and railings only: walls don't come apart. A plan's Age is read when the plan is made, so changing Age in Play changes the look at once but not how strong the wood is until the plan is made again. Broken pieces come back when Play stops.
