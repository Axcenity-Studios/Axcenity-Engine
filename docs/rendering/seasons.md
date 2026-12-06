# Seasons

A `Season` inside Lighting sets the time of year (seasons S1 and S3 of [the plan](../research/foliage-grass-seasons.md)). Through autumn a tree's leaves turn yellow, orange or red cluster by cluster and fall, until in winter only a few brown ones hang on; in spring they come in light and fresh; low plants and grass dry to straw in late summer and autumn. The first Season in Lighting is used. Without one, or in the middle of Summer, nothing changes, and it costs nothing: one uniform a frame and a few instructions per leaf corner and pixel.

## The object

| Property | Default | What it does |
|---|---|---|
| `Season` | Summer | `Enum.Season`: Spring, Summer, Autumn or Winter. |
| `Progress` | 0.5 | How far through it, 0 (its start) to 1 (the next one's start). |
| `Strength` | 1 | How much it shows, 0 (high summer whatever it says) to 1. |
| `FollowsWeather` | true | Lying snow takes it toward deep winter as the snow settles. |

Insert it from Insert ▸ Lighting ▸ Sky (or the Explorer's Insert menu, Season); it always goes into Lighting.

## How

`scene/src/season.rs` turns the object into `render::Season`: four values from 0 to 1, how far leaves have turned (`turned`), the share of clusters fallen (`bare`), how dry low plants are (`dry`) and how fresh leaves are (`fresh`), read off `YEAR`, a few points through the year eased between (summer's middle is all 0). `follows_snow` is the Strength when `FollowsWeather` is on. The renderer's `Season::uniform` takes the values toward deep winter (`WINTER`: all turned, 95% fallen, dry) by the eased `Weather::snow` (from 0.05 cover, all the way by 0.5), so trees go bare as the snow settles over the Weather's `TransitionTime`, and puts them in `Frame::season`.

What changes, all in shader.wgsl:

- **Which leaves.** A standard material that lets light through (`translucency` above 0), not glossy (ivy, laurel) and not evergreen (`deciduous_leaf`; `Material::is_deciduous_leaf` on the CPU). `Material::evergreen` comes from a glTF material's `extras` (`axcenity_evergreen: true`, also kept in cooked models) and from a tree recipe's `Leaves::evergreen` (Tree Studio's Evergreen toggle; needle looks are always evergreen, `Leaves::keeps_leaves`).
- **Colour** (`seasoned_leaf`, after `leaf_tone` in `lit_leaf`). A tall plant's leaf (over `LEAF_GROUND_HEIGHTS`) turns when `turned` passes its cluster's turn (its foliage mask times `SEASON_TURN_WAIT`; a leaf without data turns with its whole plant), to a colour between yellow, orange and red picked per tree from where it stands; past half fallen, the leaves left go brown. Spring mixes in a light yellow-green, and a low plant's leaves dry toward straw. Every colour keeps the leaf's own brightness times a factor (`SEASON_BRIGHTNESS`), so a dark wood stays dark.
- **Falling.** A cluster falls when its foliage mask (a per-cluster random value a generated tree writes, `procedural`'s `tree/leaves.rs`) is under `bare`: `item_vertex` (the scene, the prepass, outlines) and `vs_shadow_cut_out` put its corners at one point outside the view (`FALLEN`), so nothing of it is drawn or casts a shadow. The motion pass (`vs_motion`, which has no material) does the same for an item whose fade comes `MOTION_SHEDS` up (renderer/temporal.rs marks deciduous leaves so), so TAA gets no motion from leaves that aren't there. Only meshes with foliage data drop leaves (Tree Studio's trees); other leaves only change colour.
- **Ray traced shadows** thin a shedding tree's crown by the same share: its cut-out slot is marked (`CutOutRaw` `uv_offset.w`, set where the material is deciduous and the mesh has foliage data) and `casts_on_this_ray` lets that share of rays through, pixel by pixel, as near the end of a shadow's reach. The mark is fixed per item, so the ray traced still-group cache needs nothing new.
- **Grass.** A GrassLayer's dryness is raised toward 1 by `dry` (`renderer/grass.rs`, `field_uniform`).

## Limits

- Ray traced AO and GI, reflections and the path tracer still see every leaf (S4, BLAS steps, is not built).
- Untextured leaves (opaque, drawn by `vs_shadow`, which has no material) keep their shadow-map shadow.
- A tree grown before evergreen existed keeps a model without the mark until it's grown again (open and save it in Tree Studio); a needle look is evergreen whatever its recipe says.
- A `Climate` ([climate.md](climate.md)) sets `Season` and `Progress` from its calendar during Play.
- Not yet: `TransitionTime`, environment presets and the sequencer carrying it, profiles per material (S2) and a Season section in Lighting's properties (S5).
