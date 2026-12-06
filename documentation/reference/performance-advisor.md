---
description: The Performance Advisor finds what makes your game slow, shows the evidence for each finding, and offers fixes you preview, confirm and undo.
icon: gauge
---

# Performance Advisor

**View > Panels > Performance Advisor** looks at your game and lists what is likely to make it slow. Press **Analyze** after playing the game for a while. Nothing changes until you apply a fix.

The Advisor keeps two kinds of findings apart:

- **Measured on this computer.** These come from measurements: the viewport's last frame, your last Play test, and the Profiler's script recording. They say what really happened here.
- **Rules of thumb, not timed.** These come from what is in your world and its models, such as how many lamps cast shadows. They are often worth fixing, but they weren't measured.
- **How real it looks.** These aren't about speed. They check the world's content and setup for the usual reasons a scene looks less real: colours no real surface has, materials equally shiny all over, a sun that doesn't match the sky picture, exposure set by hand, and no colour grading. Fixing them costs no frame time.

Each finding has a severity (High, Medium or Low), the evidence with its numbers, what to do, a **Select** button for the objects it's about, and **Learn more**, which opens its section below.

The Advisor never promises a gain it didn't measure. To see what a change gains, record a Profiler report (**Profiler > Reports > Record**) before and after it and compare the two. See [Debugging and performance](../learn/debugging-and-performance.md).

## Fixes

Some findings offer a fix. **Preview fix** lists every property it would change, with the old and new values, and what else the fix changes besides speed. **Apply…** asks you to confirm first. To apply several fixes together, tick **Batch** on each and press **Apply picked fixes…**. Applied fixes are one undo step, so **Undo** in the panel or **Edit > Undo** takes them all back.

A fix only changes values that are still the way they were when you pressed Analyze. If you changed one since, the fix leaves it alone and tells you. Fixes are off during Play.

## Many draw calls

Measured. It appears when the last frame needed more than 2,000 draw calls, and is High above 5,000. The evidence splits them into the scene, the depth prepass and shadows, with the time the CPU took to record the frame.

Objects that share a mesh and a material are drawn together. Reuse meshes and materials, group small parts that never move into one mesh (**Group as Mesh**), and let far objects use levels of detail.

## Shadows take most draw calls

Measured. It appears when shadows made more than half of the last frame's draw calls. Turn off **CastShadow** on small or far objects whose shadows nobody sees, turn off **Shadows** on lamps that don't need them, or try a lower **Shadow quality** in the graphics settings.

## Textures over their memory budget

Measured. Textures seen in the last frame need more memory at full size than the graphics settings' **Texture memory** allows, so the least recently seen are drawn at lower detail. It is High at one and a half times the budget or more. Use textures no larger than they appear on screen, share texture sets between materials, or raise **Texture memory** if the graphics card has room.

## Meshes over their memory budget

Measured. Meshes in the last frame need more than their budget, half of **Texture memory**. Simplify the densest models, or raise **Texture memory**.

## A script held up a frame

Measured, from the Profiler's **Scripts** tab. Press **Record** there while playing, then Analyze. It appears when one run of a script took 8 ms or more without yielding, and is High from 33 ms, which misses two frames at 60 frames a second. Split long work over frames with `task.wait()`, keep loops out of handlers that fire often, and do heavy setup once.

## Scripts that take the most time

Measured, from the same recording. It lists the pieces of work that took a quarter or more of all the scripts' time (at least 50 ms). The Scripts tab's **Functions** view shows which lines take it.

## Unanchored parts that never moved

Measured. During Play the Advisor watches unanchored parts. When you stop, it lists the parts that moved less than 0.05 units and 1 degree the whole time. The Play test must last at least 5 seconds. Characters, Tools, seats, and parts with scripts, prompts, click detectors, joints or movers aren't watched, because something could move them later.

The fix anchors them. Anchored parts never fall, roll or get pushed, so check that nothing should move them later, such as an explosion, a script or a player bumping into them.

## Detailed meshes without simpler copies

Rule of thumb. A model in the world has 10,000 triangles or more with no simpler copy, or its simplest copy still has that many. It is drawn whole however far away it is. It is High when its copies add up to a million triangles. Open it in the **LOD Inspector** to see its levels. Add simpler copies (`_LOD1`, `_LOD2` meshes) or a far stand-in (`_PROXY`) to the model, or reduce the triangles in its leaves.

## Many lamps cast shadows

Rule of thumb. More than 8 enabled lamps have **Shadows** on, and it is High above 24. Each one draws the objects around it again into its own shadow views when something near it moves. Keep shadows for a few big lamps the player notices.

The fix turns shadows off only on lamps that reach 8 units or less. This changes the look: their light will pass through walls and objects nearby.

## A big world without streaming

Rule of thumb. The World has more than 20,000 parts and **StreamingEnabled** is off, so every player loads all of them when they join. Turn on **StreamingEnabled** on the World. There's no automatic fix, because scripts on clients then have to wait for parts with `WaitForChild`. See [Multiplayer and networking](networking.md).

## A Model that streams all at once

Rule of thumb. With streaming on, a Model of loose parts streams as one piece. A piece with more than 1,000 Instances loads all at once when a player comes near. Put its parts in Models or Folders by area, so that each one streams on its own.

## Colours too bright, dark or saturated

How real it looks. A model's material or a part's colour reflects less than 30 or more than 240 of 255 of the light (its sRGB brightness), or is over 90% saturated and bright. Real non-metal surfaces stay between about 30 (charcoal) and 240 (fresh snow), and few are fully saturated, so outside that range light bounces and shades wrongly: the surface looks painted, or seems to glow. Metal, glass, glowing (Neon or emissive), see-through and leaf materials, skin, hair and cloth, and parts drawn by a SurfaceAppearance or a MaterialVariant (whose colour only tints them), aren't checked. Tone the base colour or its texture into the range, and use emission for something that should glow.

## Materials with one roughness everywhere

How real it looks. At least 3 textured materials in the world, and at least half of them all, have no roughness map, so each is equally shiny everywhere. Real surfaces are rougher in some places than others (worn edges, dust, wet patches), and that variation is much of what reads as real up close. Give them roughness maps.

## The sun is away from the sky picture's sun

How real it looks. Lighting's **SkyImage** shows a clear sun more than 10° from where **ClockTime** and **GeographicLatitude** put the world's sun, which casts the shadows. The light then comes from one way and the bright part of the sky from another. The fix sets **ClockTime** and **GeographicLatitude** so the sun stands where the picture's does. A script that sets **ClockTime** moves it again. Overcast and night pictures, and PNG or JPEG skies (whose sun can't be brighter than white), have no clear sun and aren't checked.

## Exposure set by hand

How real it looks. Lighting's **AutoExposure** is off, so the picture is as bright in a dark room as in the open sun. The fix turns **AutoExposure** on. It changes the look: the picture brightens in the dark and darkens in bright light, as a camera does. Use **ExposureCompensation**, **MinExposure** and **MaxExposure** to keep a dark scene dark. An **ExposureEffect** in a **GraphicsVolume** stops applying while it's on.

## No colour grading

How real it looks. Lighting has no **ColorCorrectionEffect** and the world has no **GraphicsVolume**. A ColorCorrectionEffect sets the picture's overall tint, contrast and saturation, and GraphicsVolumes change them by area: cooler in shade, warmer by a fire, hazier in a valley. Keep it subtle.
