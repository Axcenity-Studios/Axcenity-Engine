# Water

Where the water is and what it does to what's in it: the advanced physics program's AP1 ([research/advanced-physics/README.md](../research/advanced-physics/README.md), section 8.1). How water is drawn is [rendering/water.md](../rendering/water.md).

**Built so far (AP1a):** one query for where the water is, shared by every host and the server; the `WaterVolume` class; the water properties on Terrains and WaterVolumes; `workspace:GetWaterAt`. Nothing floats or swims yet: buoyancy and drag (AP1b), waves that move what floats (AP1c) and swimming (AP1d) follow.

## Bodies of water

`core::water` (`crates/core/src/water.rs`) reads three kinds:

| Kind | Where | Surface |
|---|---|---|
| A Terrain's flood | A Terrain with `Water` on: every point over its footprint where the ground is below `WaterLevel` | `WaterLevel` |
| A Terrain's painted water | Each cell the Water brush painted (`TerrainData::water`) whose ground is below its level | The cell's level (the cell that the point is over; the drawn mesh averages corners, so they can differ by a little at a cell's edge) |
| A `WaterVolume` | Inside its box, turned or not, whatever its Shape | Its top: straight up from the point to where the line leaves the box. For a turned box, its highest face over that point |

Over a hole in the terrain the flood and painted water go down for ever (there's no floor). Off the terrain's footprint, the Terrain has no water.

Where waters overlap, the higher `Priority` wins (a Terrain's water is 0), then the higher surface. A pool (WaterVolume, Priority 1) sunk into a lake is the pool's water, even though its surface is lower than the lake's.

Surfaces are **at rest**: the drawn waves don't move what floats unless the body of water's `WavePhysics` is on (off by default; it does nothing until AP1c).

## The query

- `WaterBodies::of(world)` reads the world's water once: a short list sorted by priority, each with a world bounding box, a Terrain's data shared (`Arc`). A world without water gives an empty list.
- `WaterBodies::at(point)` answers for one point without reading the world again: `None` above the water or outside it, or a `WaterSample` with the body (`source`), the `surface` (world Y), the `depth` under it, and its `WaterPhysics`.
- `water_at(world, point)` does both, for one-off questions (scripts).

The renderer draws the same water from the same properties (`scene/src/terrain_water.rs`): a WaterVolume is drawn on the water grid stretched to its box (the top face is the surface), like a Part with a water material, and Terrains as before.

## Properties

The same on Terrains and WaterVolumes:

| Property | Default | What it does |
|---|---|---|
| `FluidDensity` | 1 | The water's density in parts' units (fresh water's). Kept between 0.01 and 100. Plastic, Glass and Neon are 1.0 too, so they will hover (decision D1, Paul 2026-12-02: real units; Wood 0.35 floats, Metal 7.85 sinks) |
| `FluidDrag`, `FluidAngularDrag` | 1, 1 | How fast what's under water loses speed and spin, a share a second |
| `WaterCurrent` | (0, 0, 0) | How the water flows, units a second |
| `Buoyancy` | true | Whether it holds things up (decision D2: on for terrain water too) |
| `Swimmable` | true | Whether characters swim in it |
| `WavePhysics` | false | Whether what floats rides the waves (decision D3: off) |

A WaterVolume also has the water's look (`WaterColor`, `WaterClarity`, `WaveHeight`, `WaveLength`, `WaveSpeed`, `WaveDirection`, `WaveVariation`, as a Terrain has), `Enabled` (off, it holds no water but is still drawn) and `Priority`. Its Part defaults: anchored, `CanCollide` and `CanQuery` off, no shadow, 32 × 8 × 32, `Color` a pale blue that tints what's seen through it. Insert it from the Explorer (Insert ▸ Water Volume, sunk so its surface is a unit below the focus point). The Properties panel's **Water** section shows these on both classes.

A Part with a water material is still only drawn as water: to make it hold water, use a WaterVolume. Existing projects don't change: their terrain water gets the properties at their defaults, and nothing reads them until AP1b.

## Scripts

`workspace:GetWaterAt(position)` returns nil, or a table with `Instance` (the Terrain or WaterVolume), `Surface`, `Depth`, `Density`, `Current`, `Buoyancy` and `Swimmable` (`script/src/water.rs`). A Terrain's own `GetWaterLevelAt` and `IsUnderwater` (`docs/terrain.md`) still answer for that terrain alone.

## Multiplayer

The class and its defaults raised `net::PROTOCOL_VERSION` to 22. The query reads only replicated properties and terrain data, so a server and its players agree on where the water is.

## Tests

- `core/src/water_tests.rs`: an empty world; a volume full to its top; turned volumes (a quarter turn about X, 45° about Z); a flood only where the ground is below its level and inside the footprint; painted water and a flood at the same level giving the same depth; priority, then the higher surface; values kept sane; a hole's water all the way down; both classes having the properties.
- `script/src/water_tests.rs`: `GetWaterAt` from a script, nil above, an error for a non-Vector3.
- `scene/src/terrain_water.rs` (`volume_tests`): a WaterVolume (even with Shape Ball) drawn once, on the water grid at its box, with its own look; not drawn when fully see-through.
