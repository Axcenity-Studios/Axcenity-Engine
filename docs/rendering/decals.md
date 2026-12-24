# Decals

Pictures laid on surfaces (Phase 75): a Part's `Decal` on one face, and a `ProjectedDecal` box that paints whatever solid surfaces are inside it. `render` receives both in the draw list only; `scene` makes them from the Instances.

## Decal (a Part's face)

A `Decal` inside a part puts its `Texture` on the face its `Face` names (`Enum.NormalId`: Front is -Z, then Back, Left, Right, Top, Bottom), tinted by `Color3` and faded by `Transparency`. With `StudsPerTileU` and `StudsPerTileV` at 0 the picture is stretched once across the face; above 0, one copy covers that many units and it repeats (`Material::uv_scale`). Seen from outside, the picture is upright and unmirrored: on the side faces its top is +Y; on Top its top is toward -Z (Front), on Bottom toward +Z.

`scene/src/decals.rs` draws it as a `DrawItem` on `render::decal_quad()` (a 1×1 square facing +Z) laid over the face of the part's box (`Size`, whatever its `Shape`), 0.002 units off it, with `DecalRole::Decal`. The renderer then:

- draws it with the see-through items, so the texture's alpha blends even at `Transparency` 0, and it casts no shadow;
- moves its depth toward the camera by `DECAL_DEPTH_BIAS` (shader.wgsl, `vs_main`; 1e-6 of clip-space depth), so it never fights the face beneath for depth, near or 600 units away;
- leaves it out of the prepass, so projected decals don't land on it.

Face decals are drawn at every graphics quality.

## ProjectedDecal

A box (`Position`, `Orientation`, `Size`) whose picture faces its front, -Z (a CFrame's `LookVector`), and is projected along Z through the box. `Size` is the picture's width and height, then the box's depth. The default `Orientation` (90, 0, 0) faces up, so a new one lies on the ground. `FadeAngle` (75 by default) is how far a surface may turn from the picture's facing before it's gone: fully drawn to half that angle, fading out over the rest. `IgnoreCharacters` (on by default) leaves characters' parts bare. `OnlyOnSnow` (off by default) shows it only where snow lies, by as much as lies there (`weathered_lying`'s `snow`), as slush pressed into the snow: its picture's color in place of the snow's, at roughness 0.35 (`SLUSH_ROUGHNESS`) where the picture is dark, and as dry packed snow (roughness 0.62, `PACKED_SNOW_ROUGHNESS`) where it's light (its brightest linear channel from 0.32 to 0.5, `PACKED_SNOW`: a lane's trodden middle, a path), on the snow's own normal (its swells and prints), with no snow laid over it; with no snow it's gone, and while no snow lies anywhere (`Weather::snow` 0) it isn't drawn at all, so it takes none of the nearest places the quality allows (`kept_decals`). For tyre ruts, trodden paths and the slushy band along a curb or round a tree's foot (Midnight Avenue's Snow Night, 2026-12-20). It's packed in `DecalRaw::params.w`.

### Surface maps

A ProjectedDecal can carry its own surface as well as its picture (`render::DecalSurface`, from `scene`'s `decal_surface`), so a crack, a pothole patch or a trail has edges that catch the light, not only colour. Each map is read where the picture is:

- `NormalMap`: an OpenGL normal map (green up the picture). Its tangent runs along the picture's right (the box's -X), its bitangent up the picture (+Y), and it's laid on the prepass's normal (Gram-Schmidt), so it bends the surface it lands on rather than replacing it. Blue is rebuilt from red and green, so a two-channel (BC5) map works. `NormalStrength` (1 by default, 0 to 4) scales its tilt.
- `RoughnessMap`: roughness in red, in place of `Roughness` (0.8 by default, 0.02 to 1).
- `HeightMap`: height in red, white at the surface, black the deepest. Its hollows are darkened (the screen's occlusion times 0.45 to 1, `HOLLOW_OCCLUSION`) and passed to `weathered_lying` as cavity, so rain pools and grime gathers in them. With `Depth` (units, 0 by default) the picture sinks in by parallax occlusion: 12 steps along the view ray through the box looking straight in, up to 32 at a low angle, its shift no longer growing below about 12° from the surface so a hole's far wall isn't smeared (`parallax_uv`), only within 40 units of the camera (fading from 24) and never for `OnlyOnSnow`.

The maps are read linear (the picture sRGB); a decal waits until every one of its pictures and maps is on the GPU (`DecalPass::uploaded`), and decals sharing all four are one instanced draw. Which maps a decal has and its depth (as a share of its box's depth, at most half) are `DecalRaw::surface`. A decal without maps draws exactly as before.

The built-in wear decals are made at random, like the rocks and trees: `procedural::wear_decals` (`WearDecal`, twenty kinds in four groups) paints each one from a seed onto the engine's own ground photos (the road asphalt, the Concrete material and the terrain gravel, dirt, mud and sand, credited in `NOTICE`), at 2.5 mm a pixel and its real size, with all four maps. **Cracks**: asphalt cracks (wide, spalled, with loose stones and a dark floor), alligator cracking (optionally in a rut), tar-sealed cracks and concrete joint and corner cracks. **Holes and patches**: an open pothole (broken walls, chunks, sometimes water), a tar-sealed patch, a cold patch and a concrete utility trench. **Paint, rubber and oil**: worn and chipped white and single or double yellow lines, a faded crosswalk, skid marks, a burnout's rings and an oil stain with a rainbow sheen. **Dirt and debris**: gravel and sand drifts, vehicle debris (glass, plastic, a tyre shred), gravel, leaves or litter against a curb and a worn dirt trail. Shapes wander (curvature noise with kinks, never straight runs), and the same kind and seed always give the same maps (`WearDecal::generate(seed, &Grounds)`); its files are `assets/decals/<Name>-<seed as 8 hex digits>_{color.png,normal.jpg,roughness.jpg,height.jpg}` (`files(seed)`, read back by `from_picture`). What each one is, its size, depth and how it lies is `WearDecal`, so the editor and the road tool place them alike. `wear_along(line, width, wear, amount, seed)` lays them along a road's or path's middle: `Wear::Asphalt` (cracks, alligator and sealed cracks, potholes, patches, skid marks down a lane, oil stains, inside the width, one place every 10 units), `Wear::Gutter` (curb gravel, leaves and litter end to end along both edges, top edge against the curb) and `Wear::Trail` (a dirt trail down the middle, as wide as `width`); `amount` is the share of places that get one, a road uses `LOOKS_A_ROAD` looks of each kind (`road_look`), and each `PlacedWear::properties()` makes its ProjectedDecal. The editor makes a look's maps into the project's `assets/decals/` when it's first used.

`scene` hands each one to the renderer as a `render::Decal` in `DrawList::decals` (`projected_decal`). Parts inside anything that holds a character controller or a Humanoid get `DecalRole::Character` (`Characters`).

Drawing (`render/src/renderer/decals.rs`, `decal.wgsl`):

1. The prepass draws solid items' depth and view-space normals; a character's write 0.5 in the normal's alpha instead of 1 (`fs_prepass`, from `InstanceRaw::sway.w`, the decal role). While the list has decals the settings draw, the prepass is kept alive (`ScenePipeline::decals`, `targets_used`) and its depth is bound to frame binding 15 (`bind_frame`).
2. In the scene pass, after the sky and before screen-space outlines and see-through items, each decal's box is drawn back faces only, with no depth test, so it covers its pixels even with the camera inside it. One instanced draw per run of decals sharing a picture.
3. Each pixel reads the prepass's depth, finds the world point there, and keeps it only if it's inside the box (`inverse` of its transform). So the decal follows any shape (terrain, spheres, stairs) with no gaps, and never fights the surface for depth, since it uses that surface's own depth. The texture's coordinates come from the point's place in the box; their gradients are worked out before anything is discarded and capped (`MAX_GRADIENT`) so edges don't blur.
4. It's faded by the angle between the prepass's normal and the picture's facing, lit by `light_surface` like any surface (its `Roughness` or `RoughnessMap`, its `NormalMap` on the surface's normal, ambient occlusion from the screen times its hollows), fogged, and blended premultiplied over the surface. A plain decal lies under the snow: its alpha is multiplied by 1 minus the snow lying there (`weathered_lying`'s `snow`, then `light_weathered`), so where snow covers it the surface's own snow shows, shaded by the surface's own maps. Until 2026-12-23 it drew snow of its own over itself, lit without the ground's occlusion map, so under falling snow Paul's Overgrown Street was strewn with round, pale blotches wherever its 49 leaf decals lay.

See-through items, water and face decals aren't in the prepass, so projected decals don't land on them.

A decal whose picture is still uploading on the renderer's thread (`set_background_uploads`) isn't drawn until it's there, where a part's texture draws white meanwhile: a whole white box over the ground on the first frames looked like a bug (2026-12-06, Overgrown Street's puddles and leaf decals). A decal with no picture draws its colour at once.

## Quality

Projected decals follow the graphics quality preset (`Quality::decal_limits`, `EffectiveGraphics::decals`). There's no separate override.

| | Low | Medium | High | Ultra |
|---|---|---|---|---|
| Projected decals drawn, nearest first | none | 128 | 512 | 1024 |
| Within | | 150 units | 300 | 600 |

The nearest within the distance (to the box's surface) that touch the view are kept, then drawn in the list's order, so a newer decal paints over an older one. The farthest fade out over the last tenth of the distance. `RenderStats` counts `decals_drawn` and `decals_left_out`. At Low the prepass isn't kept for them.

## Spawned decals

`workspace:SpawnDecal(texture, cframe, size, lifetime)` (`script/src/decals.rs`) makes a ProjectedDecal named `SpawnedDecal` in the Workspace at `cframe`, facing its LookVector, `size` units (a Vector3, or a number for a cube), and returns it. It fades out over the last second of `lifetime` (10 seconds if left out; over the last quarter of a shorter one) by raising its `Transparency`, then is destroyed. The Workspace's `MaxSpawnedDecals` (200) caps how many each side keeps: past it, the oldest is destroyed first. Spawned decals belong to the side, not to a script. A server's replicate like any Instance; a LocalScript's stay on its device.

For bullet holes, raycast and face the hit's normal:

```lua
local hit = workspace:Raycast(origin, direction * 200, params)
if hit then
	workspace:SpawnDecal("assets/textures/hole.png",
		CFrame.lookAt(hit.Position, hit.Position + hit.Normal), 0.6, 30)
end
```

The **spawn decal** block (Looks) is `workspace:SpawnDecal(texture, CFrame.lookAt(Vector3.new(), facing) + position, size, seconds)`.

## In the editor

Insert ▸ Effects has **Decal** (into the selected part) and **Projected Decal** (at the camera's focus point, lying on the ground). Both save in `world.json` like any Instance. The ribbon's Effects group has them under **Decals**, with the wear decals under their four group headings (each with its icon and a line on what it is), **New look for the selected wear decals** and **Road Wear scatter palette** (`editor/src/app/wear_decals.rs`). Every Insert of a wear decal is a new random look (a fresh seed); **Leaves against a curb** also brings real 3D fallen leaves (`WearDecal::props`: drifts of the ground plants' `LeafLitter` at their own size, overlapping along the curb with their far side under it, and a twig or two, as anchored MeshParts without collision or shadows), in a Model with its decal, which is moved down so its box reaches only 2 cm above the ground and doesn't paint the leaves flat (`keep_off_props`, `ABOVE_PROPS`; `prop_parts` makes the pieces' MeshPart properties, and a road's `PlacedWear::prop_parts` and `properties` do both); the decal does the dirt and flat leaves, the models the height; New Look makes the selected wear decals again with fresh seeds where they are, in one undo step, and with nothing chosen says to select one first. A wear decal lands on what the middle of the view looks at, facing up off it at its real size; lines, tracks and the trail run the way the camera looks, and curb gravel, leaves and litter lie across the view with their top edge away from the camera, against the curb it looks at. The Road Wear palette is mostly asphalt and alligator cracks, with sealed cracks, patches, skid marks, oil stains and gravel drifts, each its own new look at 80% to 120% of its real size, for the Scatter pane's Paint decals; a decal the brush lays from a wear decal's picture brings its maps and a depth for its size (`scattered_surface`). The Properties panel shows the maps under **Decal Surface**. The ribbon commands are in Ctrl+K too.

The Scatter pane's **Paint decals** brushes ProjectedDecals onto the ground from a palette's pictures, with a random turn, size and opacity each (stains, tire tracks, grit round a wall's foot): [../editor/scatter.md](../editor/scatter.md). What the limits above mean for it: projected decals suit dressing a place (a yard, a road junction, under a vehicle), not covering a map. At Low none is drawn, so nothing a player must see should be a projected decal. At Medium the nearest 128 within 150 units of the camera are drawn, so the brush stops by default where 128 already lie within 150 units of a new one: a camera standing at any of them then draws every one near it, at Medium and above. It's a rule of thumb, not a guarantee: the renderer counts from the camera, so a camera between two full groups more than 150 units apart can still have more than 128 in reach, and the farthest are left out. 128 is about one 4-unit stain for every 550 square units of a 150-unit circle, or all of them round one house. Unticking the limit allows 1,024 within 600 units (Ultra's), where Medium and High players see only the nearest 128 or 512. For dirt that has to cover ground at every quality, paint a terrain layer instead (the Terrain Studio's Paint tool, or a TerrainPath's shoulder).

`crates/samples/projects/decals` is the example: a dashed road marking over a hill of terrain, a puddle, an arrow Decal on a sign, a tiled Decal on a crate's top, and a Blaster Tool (press 1, click) that leaves bullet holes on the target.

## Tests

- `render/src/renderer/tests/decals.rs`: a road marking on a ball's curved top covers every pixel of its strip and nothing clearly outside, from a camera moving between frames, at Medium and High; a picture faces its LookVector unmirrored with its alpha; `IgnoreCharacters`; none at Low (and no prepass kept); a face decal shows over its face at 6, 60 and 600 units at every quality; a decal with the camera inside its box; an `OnlyOnSnow` decal is darker slush in the snow and gone without snow; a normal map tipped away from the sun darkens a decal (strength 0 doesn't), a black height map shades its hollows (white doesn't), and with `Depth` the picture shifts by parallax up close and not at 60 units. `renderer/decals.rs`: `DecalRaw::surface` says which maps a decal has and its depth in its box. `render/src/renderer/tests/weather.rs`: a leaf decal on ground with an occlusion map changes nothing under lying snow (`leaf_decals_on_the_ground_are_buried_by_the_snow`: 4096 pixels of 4096 before, 0 after).
- `scene/src/decals.rs`: a Decal covers each face facing out; color, transparency and tiling; a ProjectedDecal's box and its surface maps; which parts are a character's.
- `procedural/src/wear_decals.rs`: every wear decal has its own name, group, files for a seed (read back from its picture) and real size, its properties make a ProjectedDecal, and each is made at its real size, fading out before its edges, the same for a seed and different for another, with holes and the trail reaching most of their depth; `wear_along`'s asphalt wear stays inside the road facing up and repeats for a seed, gutter wear lines both curbs with its top edge against them, and a trail runs down the middle as wide as the path. `editor/src/app/wear_decals.rs`: every ground photo the decals are made of is in the editor, writing makes a look and keeps a project's own file, a wear decal faces up and lines run the way you look, the Road Wear palette's sizes, and a scattered wear decal takes its maps.
- `script/src/decal_tests.rs`: SpawnDecal's placement, fade and end, the cap, and its errors. `blocks/src/tests.rs`: the block's Lua, its round trip and a run.
- `procedural/src/decal_scatter_tests.rs` and `editor/src/app/scatter_pane_tests.rs`: the Scatter pane's decal brush (layout, spacing, the limit, one undo step a stroke).
- `player/src/tool_tests.rs`: 500 shots from the `decals` sample' Blaster leave the newest 200 holes on the target. `player/src/decal_tests.rs`: the example's decals save, reload and export, drawing the same pixels. `editor/src/app/decal_tests.rs`: Play's decals are the exported game's. `player/src/bench_tests.rs`: `bench_500_bullet_holes_in_the_graphics_reference_scene` ([performance.md](performance.md)).
