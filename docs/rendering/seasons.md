# Seasons

A `Season` inside Lighting sets the time of year (seasons S1 and S3 of [the plan](../research/foliage-grass-seasons.md)). Through autumn a tree's leaves turn yellow, orange or red cluster by cluster and fall, until in winter only a few brown ones hang on; in spring they come in light and fresh; low plants and grass dry to straw in late summer and autumn. The first Season in Lighting is used. Without one, or in the middle of Summer, nothing changes, and it costs nothing: one uniform a frame and a few instructions per leaf corner and pixel.

## The object

| Property | Default | What it does |
|---|---|---|
| `Season` | Summer | `Enum.Season`: Spring, Summer, Autumn or Winter. |
| `Progress` | 0.5 | How far through it, 0 (its start) to 1 (the next one's start). |
| `Strength` | 1 | How much it shows, 0 (high summer whatever it says) to 1. |
| `FollowsWeather` | true | Lying snow takes it toward deep winter as the snow settles. |
| `FollowsCalendar` | true | The look comes from `Season` and `Progress`; false: from the four below (a Climate sets it false). |
| `LeafColor`, `LeafFall`, `Dryness`, `Freshness` | 0 | How far leaves have turned, the share fallen, how dry low plants are, how fresh spring's leaves are, when `FollowsCalendar` is off. |
| `LeafLitter` | 0 | Fallen leaves on the terrain, 0 to 1 (always shown). |
| `LitterFreshness` | 0 | The share of them still in autumn colours (the rest brown). |
| `FallingLeaves` | 0 | How many leaves fall from crowns round the camera now, 0 to 1. |

Insert it from Insert ▸ Lighting ▸ Sky (or the Explorer's Insert menu, Season); it always goes into Lighting.

## How

`scene/src/season.rs` turns the object into `render::Season`: four values from 0 to 1, how far leaves have turned (`turned`), the share of clusters fallen (`bare`), how dry low plants are (`dry`) and how fresh leaves are (`fresh`), read off `YEAR`, a few points through the year eased between (summer's middle is all 0). `follows_snow` is the Strength when `FollowsWeather` is on. The renderer's `Season::uniform` takes the values toward deep winter (`WINTER`: all turned, 95% fallen, dry) by the eased `Weather::snow` (from 0.05 cover, all the way by 0.5), so trees go bare as the snow settles over the Weather's `TransitionTime`, and puts them in `Frame::season`.

What changes, all in shader.wgsl:

- **Which leaves.** A standard material that lets light through (`translucency` above 0), not glossy (ivy, laurel) and not evergreen (`deciduous_leaf`; `Material::is_deciduous_leaf` on the CPU). `Material::evergreen` comes from a glTF material's `extras` (`axcenity_evergreen: true`, also kept in cooked models) and from a tree recipe's `Leaves::evergreen` (Tree Studio's Evergreen toggle; needle looks are always evergreen, `Leaves::keeps_leaves`).
- **Colour** (`seasoned_leaf`, after `leaf_tone` in `lit_leaf`). A tall plant's leaf (over `LEAF_GROUND_HEIGHTS`) turns when `turned` passes its cluster's turn (its foliage mask times `SEASON_TURN_WAIT`; a leaf without data turns with its whole plant), to a colour between yellow, orange and red picked per tree from where it stands; past half fallen, the leaves left go brown. Spring mixes in a light yellow-green, and a low plant's leaves dry toward straw. Every colour keeps the leaf's own brightness times a factor (`SEASON_BRIGHTNESS`), so a dark wood stays dark.
- **Falling.** A cluster falls when its foliage mask (a per-cluster random value a generated tree writes, `procedural`'s `tree/leaves.rs`) is under `bare`: `item_vertex` (the scene, the prepass, outlines) and `vs_shadow_cut_out` put its corners at one point outside the view (`FALLEN`), so nothing of it is drawn or casts a shadow. The motion pass (`vs_motion`, which has no material) does the same for an item whose fade comes `MOTION_SHEDS` up (renderer/temporal.rs marks deciduous leaves so), so TAA gets no motion from leaves that aren't there. Only meshes with foliage data drop leaves (Tree Studio's trees); other leaves only change colour.
- **Ray traced shadows** thin a shedding tree's crown by the same share: its cut-out slot is marked (`CutOutRaw` `uv_offset.w`, set where the material is deciduous and the mesh has foliage data) and `casts_on_this_ray` lets that share of rays through, pixel by pixel, as near the end of a shadow's reach. The mark is fixed per item, so the ray traced still-group cache needs nothing new.
- **Grass.** A GrassLayer's dryness is raised toward 1 by `dry` (`renderer/grass.rs`, `field_uniform`).
- **Species.** `Material::season_shift` (-1 to 1; glTF `extras` `axcenity_season_shift`, kept to sevenths in a cooked model's leaf flags; Tree Studio's leaf looks: birch 0.4, willow -0.4, autumn oak -0.5) rides in `Maps::shading.w` at 0.4 a whole shift (evergreen is 1), and `seasoned_leaf` takes the turn as `turned × 2^shift`: an early species is twice as far along, a late one half. It drops its leaves with the rest (the motion pass has no material to know it by).
- **Leaf litter** (`lighting.wgsl`'s `leaf_litter`, from `light_ground`, so terrain only): `Frame::climate.z` is `LeafLitter` (times Strength), `w` `LitterFreshness`. Leaves a third of a unit across, each its own way round and colour (yellow, orange, red while fresh, `WINTER_LITTER` brown once old), lie where a hash per cell is under the local share, thicker in drifts (noise) and under crowns (the weather field's canopy), none under roofs (its exposure), on ground facing up; from 0.55 of a share they make a carpet. Past 15 units they blend to their average by 50. The weather runs after it: rain darkens them, snow covers them.
- **Falling leaves** (`scene/src/weather/leaves.rs`): while `FallingLeaves` is above 0, up to 30 a second at 1 let go from cells of the weather's sky grid under a crown within 26 units of the camera (the grid is kept while leaves fall or litter lies), sink at 2.2 to 3.6 units a second swinging side to side, take 85% of the wind, spin, and settle on the grid's ground (or a roof). Each is a sprite showing one of four leaf shapes, the picture's rows each squashed further: tumbling, the row follows its spin; lying, how steeply the eye looks down on it. They lie 14 seconds and fade over 3 into the litter; at most 360 at once.
- **Blown along the ground** (stage 4): a lying leaf slides once the wind where it lies (past any shelter, [wind.md](wind.md#shelter-from-the-wind)) tops 8 units a second times its own grip (0.7 to 1.3), at 0.35 units a second for each unit a second over that, a little off the wind's line and spinning; at 1.8 times that a gust may throw it up (3 units a second, dying away over a quarter second) to fly and land again. Gusts are bands across the wind rolling downwind with it plus a slow swell (0.4 to 1.6 times the wind), so patches go together and then lie still. A step up of more than 0.4 units stops it (leaves pile against kerbs and walls); ground falling away more than that drops it off the edge. A moving leaf doesn't fade. Where `LeafLitter` lies and the wind tops the sliding wind, leaves are picked up out of the litter (up to 24 a second at LeafLitter 1 and twice that wind, half the 360 at most), turned or brown, only where less than half the wind is kept off, fading in over 0.6 seconds. Behind a wall they lie still, and falling ones drop straight down.

## Limits

- Ray traced AO and GI, reflections and the path tracer still see every leaf (S4, BLAS steps, is not built).
- Untextured leaves (opaque, drawn by `vs_shadow`, which has no material) keep their shadow-map shadow.
- A tree grown before evergreen existed keeps a model without the mark until it's grown again (open and save it in Tree Studio); a needle look is evergreen whatever its recipe says.
- A `Climate` ([climate.md](climate.md)) sets `Season` and `Progress` from its calendar during Play, and (with `DrivesLeaves`) the leaf values from its leaf year, with `FollowsCalendar` and `FollowsWeather` off.
- Falling leaves come from any crown the sky grid finds, evergreen ones too; litter lies on terrain only, not on parts or meshes used as ground.
- Not yet: `TransitionTime`, environment presets and the sequencer carrying it, profiles per material (S2) and a Season section in Lighting's properties (S5).
