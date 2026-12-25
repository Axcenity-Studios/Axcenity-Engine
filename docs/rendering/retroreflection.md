# Retroreflection

Road sign sheeting, lane studs (cat's eyes), guardrail and barrier reflectors, chevrons and the striped faces of cones, drums and barricades are retroreflective: glass beads or prisms in them send light back the way it came. At night a car's headlights light them up many times brighter than paint, seen from the driver's seat just behind the lamps; by day, with the sun anywhere but right behind the eye, they look ordinary.

## Where it's set

One value, 0 (none, the default) to 1 (high-intensity sheeting), the same everywhere:

| Where | Name |
| --- | --- |
| A material file (`*.material.json`) | `retroreflection`, merged from its `base` like the rest; the material editor's **Reflects headlights** |
| A model's glTF material | `extras.axcenity_retroreflection` (`ModelMaterial::retroreflection`; written back by `mesh_edit`'s glb writer and kept in cooked models) |
| A piece a road lays (`procedural`'s `roads::Piece`) | `retroreflection`: roads, road props, structures, signs and signals set it on their reflective pieces, and `make_road` puts it on the piece's model material |
| The renderer | `render::Material::retroreflection`, in `MapsUniform::levels.y` (`renderer/lighting.rs` `retroreflection_uniform`) |

Suggested values: 1 for sign faces and the white and orange bands of work zone devices, 0.8 for lane studs and barrier-top reflectors, 0.5 for older or dirty sheeting. Colour comes from the surface's own base colour: a red stop sign shines red, an amber stud amber.

## How it's lit

`lighting.wgsl`'s `retro_lobe` and `retroreflected`, in `shade_surface`, for standard shading only (not leaves, water, terrain, toon, skin, hair, cloth or surface shaders). For each lamp, and for the sun, it adds `base_color × radiance × visible × lobe`, on the surface's geometric normal (sheeting is flat; a normal map doesn't scatter it):

- The lobe is `retroreflection × RETRO_GAIN × exp(-(θ / RETRO_SPREAD)²) × sqrt(n·l) / π`, where θ is the angle between the light and the eye seen from the surface (`sqrt(2 (1 - v·l))`). `RETRO_GAIN` is 120 (times a white matte surface's light), `RETRO_SPREAD` 0.052 rad (about 3°, the game's view: a camera a little behind and above the headlights; real sheeting is brightest within a fraction of a degree). Past four spreads (`v·l < 0.978`) it's nothing. `sqrt(n·l)` fades it as the light comes in more slanting.
- The sun's share is `RETRO_SUN` (0.1), so a sign with the sun right behind the camera brightens a little rather than blazing in daylight.
- Every point and spot lamp gets it, sized or not, so a car's headlight SpotLights are what light signs at night. Nothing else changes for a surface without it.

Cost: one dot product per lamp per pixel on standard surfaces, the lobe only when the lamp is within about 12° of the eye.
