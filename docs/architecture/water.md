# Water

Where the water is and what it does to what's in it: the advanced physics program's AP1 ([research/advanced-physics/README.md](../research/advanced-physics/README.md), section 8.1). How water is drawn is [rendering/water.md](../rendering/water.md).

**Built so far:** one query for where the water is, shared by every host and the server; the `WaterVolume` class; the water properties on Terrains and WaterVolumes; `workspace:GetWaterAt` (AP1a). Parts float, sink and drift in it (buoyancy and drag, AP1b), and ride its waves where `WavePhysics` is on (AP1c). Characters swim in it (AP1d). What crosses its surface fast splashes, the editor's Water overlay shows what holds parts up, and the Terrain Studio sets how a terrain's water acts (AP1e). The Aquatic Playground sample shows it all (AP1f).

## Bodies of water

`core::water` (`crates/core/src/water.rs`) reads three kinds:

| Kind | Where | Surface |
|---|---|---|
| A Terrain's flood | A Terrain with `Water` on: every point over its footprint where the ground is below `WaterLevel` | `WaterLevel` |
| A Terrain's painted water | Each cell the Water brush painted (`TerrainData::water`) whose ground is below its level | The cell's level (the cell that the point is over; the drawn mesh averages corners, so they can differ by a little at a cell's edge) |
| A `WaterVolume` | Inside its box, turned or not, whatever its Shape | Its top: straight up from the point to where the line leaves the box. For a turned box, its highest face over that point |

Over a hole in the terrain the flood and painted water go down for ever (there's no floor). Off the terrain's footprint, the Terrain has no water.

Where waters overlap, the higher `Priority` wins (a Terrain's water is 0), then the higher surface. A pool (WaterVolume, Priority 1) sunk into a lake is the pool's water, even though its surface is lower than the lake's.

Surfaces are **at rest** unless the body of water's `WavePhysics` is on (off by default, decision D3): then the surface is the drawn waves' (below, "Waves").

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
| `FluidDrag` | 1 | How hard the water drags on what moves through it: 1 is water (`physics::buoyancy::WATER_DRAG`, 6 a second, below), 0 none, more for mud |
| `FluidAngularDrag` | 1 | Spin lost a second on top of that, by the share of the part under (rolling resistance for balls, which the drag above barely slows) |
| `WaterCurrent` | (0, 0, 0) | How the water flows, units a second |
| `Buoyancy` | true | Whether it holds things up (decision D2: on for terrain water too) |
| `Swimmable` | true | Whether characters swim in it |
| `WavePhysics` | false | Whether what floats rides the waves (decision D3: off) |

A WaterVolume also has the water's look (`WaterColor`, `WaterClarity`, `WaveHeight`, `WaveLength`, `WaveSpeed`, `WaveDirection`, `WaveVariation`, as a Terrain has), `Enabled` (off, it holds no water but is still drawn) and `Priority`. Its Part defaults: anchored, `CanCollide` and `CanQuery` off, no shadow, 32 × 8 × 32, `Color` a pale blue that tints what's seen through it. Insert it from the Explorer (Insert ▸ Water Volume, sunk so its surface is a unit below the focus point). The Properties panel's **Water** section shows these on both classes.

A Part with a water material is still only drawn as water: to make it hold water, use a WaterVolume. Existing projects get the properties at their defaults, so what falls into their terrain water now floats or sinks by its density (decision D2).

## Buoyancy and drag (AP1b)

`physics/src/buoyancy.rs`, run before every fixed step after the movers (`Physics::step`), on the server and every host alike.

- **Sample points.** Each collider gets up to 27 points, the middles of a grid of near-cubic cells over its box (cut evenly, so a symmetric part's points are symmetric), keeping those inside its shape. Each stands for an equal share of the shape's own volume (a ball floats by a ball's volume, not its box's). They're spread once and kept while the collider's shape is the same: a resized part spreads them again. A shape that can't say what's inside it (an open mesh) floats by its whole box.
- **Buoyancy (Archimedes).** A point whose cell reaches the water is pushed up at that point by `FluidDensity × g × its volume × the share of its cell under`, where the share goes from 0 to 1 as the surface passes the cell's height in the world (its box's height when turned). Where the push lands is what makes a raft float level, list toward a load and right itself, and a tall float capsize. A part's mass is its density × volume in the same units (`material.rs`), so one less dense than the water floats with that share of it under, a denser one sinks, and one as dense hovers.
- **Drag.** Every point under drags against its speed through the water (the current subtracted) with `WATER_DRAG × FluidDensity × FluidDrag × its volume under`. That one rule slows the body's move and its turn: the linear part per axis, decaying exponentially, and the turn through a matrix like an inertia of the points under, solved implicitly (`(1 + dt I⁻¹ J)⁻¹ ω`), so a very light part held under stops rather than shoots back. At rest floating, the drag's rate is `WATER_DRAG` itself (the water displaced weighs what the part does), so everything that floats settles in about a second, and a part twice as dense as water sinks at about `GRAVITY / 6` a second. `FluidAngularDrag` adds spin lost by the share under.
- **Current.** The drag pulls toward the water's velocity, so what floats drifts with `WaterCurrent`.
- **Cost.** Only awake dynamic bodies are looked at (a body added this frame counts); one whose colliders' boxes miss every body of water's bounds costs a box test. A body that comes to rest floating falls asleep like any other (buoyancy doesn't wake it), and costs nothing then. A world without water costs one check a step.
- **Reading the water** (`core::water::WaterCache`): the bodies of water are read again only when a Terrain or WaterVolume (or its terrain data) changes, comes or goes; other changes to the Workspace's tree only cost a look through it. When the water changes, the bodies in it before or after are woken (`buoyancy::wake_in`), so a part asleep on a lake bed floats when a flood rises and one in a drained pool falls; parts elsewhere stay asleep.
- **Not yet:** the water's own motion in waves (its orbits) doesn't drag what floats, only its current.

## Waves (AP1c)

With `WavePhysics` on, a body of water's surface is where the drawn waves are, so what floats rides them: `core::water::waves` is the vertex shader's `water_waves` (`render/src/water.wgsl`) on the CPU, the eight Gerstner waves the drawn corners move by (four at `WaveVariation` 0), with the same variation, noise and fading of waves shorter than four grid cells (a WaterVolume's grid is its box's width over 64, or, for a big one drawn in tiles, the finest tile's spacing, `waves::drawn_cell`; a Terrain's each chunk's), in the same `f32` order. `WaveLook::height_over` finds the surface over a point by walking back along the waves' sideways push to the corner that moved there (six steps). Over a Terrain the waves calm toward the shore as drawn (`water_shore`, from the depth to the ground; a volume counts as deep, since what's under it isn't known). A point between the rest and a crest is in the water: each body's bounds rise by how far its waves can reach (`WaveLook::reach`).

- **Kept matching:** `player/src/water_waves_tests.rs` runs the shader's function (cut from water.wgsl) on the GPU at 1,000 points, three wave looks, times up to an hour and three grid sizes, and compares: the largest difference is 0.006 units (lavapipe), within the 0.01 the plan asks. A change to `water_waves`' first eight waves needs the same change in `waves.rs`.
- **The game's clock** (`World::game_clock`): both the drawn waves and the physical ones run on it, so they agree, and so do every device and the server. The frame loop moves it on by each frame (`Schedule::run`); in a network game `net` sets it each frame to the server's clock (`Network::set_game_clock`): the server's own, and on a player's device the server's clock as heard from updates and motion (moving on between them, easing toward what's heard, never back), minus the smoothing `DELAY`, the moment the parts it shows are at. The player draws with it (`DrawList::time`), and so does the editor in Play; physics moves the waves to each fixed step's time within the frame.
- **Sleeping:** waves never rest, so a body in water with waves stays awake.
- **Cost:** a point in wave water costs six evaluations of eight waves (each with 9 noise reads); only bodies in such water pay.
- **Limits:** the shore's calm is from the depth to the ground, not the screen's depth the shader reads, so near a shore the two can differ a little; painted water's soft edges (`edge_mask`) aren't followed. `DrawList::time` is an `f32`, so after about a day of a server running the waves' phase coarsens (as surface shaders' time always has).

## Swimming (AP1d)

`character/src/swim.rs`, in the character controllers' own step (characters are ray-probe controllers stepped once a frame, ADR-0007, not physics bodies, so this isn't in `Physics::step`: it's time-based, as falling is). The controllers keep a `WaterCache` of their own.

- **When.** A character swims while swimmable water (`Swimmable` on) is over its chest: the point `SwimDepth` (0.7) of its standing height above its feet, under its middle. It keeps swimming until that point is a tenth of its height out of the water, so one at the surface doesn't flicker in and out. A character rising from a jump or a leap doesn't start until it comes down. Noclip flies through water.
- **How.** Across at `SwimSpeed` (12 units a second) from the keys or `MoveDirection`, plus the water's `WaterCurrent`; up at `SwimVerticalSpeed` (8) while Jump is held, down while Crouch is held (it doesn't crouch in water: a crouched character that starts swimming stands up when there's room), and otherwise toward its swimming line, where the surface is at its chest (pulled 4 a second per unit away, no faster than `SwimVerticalSpeed`). Its rise or sink closes on that at 6 a second (`SWIM_RESPONSE`, × `FluidDrag`, at least a quarter), harder in proportion to the speed above 10 units a second off it, so a fall from high up stops within a few units: a fall into deep water never lands (no `Landed`, no fall damage). It doesn't rise above its swimming line, stops under ceilings and at the bottom. On waves (`WavePhysics`) the line rides them.
- **In and out.** Walls stop it as they stop a walker, and it steps up onto walkable ground within `MaxStepHeight` as it walks, so it walks out up a bank: once its chest is out it walks, settling onto the ground with no landing. At its swimming line, Jump leaps out with the jump's own speed, as from the ground (so a ledge up to about `JumpHeight` above the water can be climbed out onto); it comes back down into the water and swims.
- **State.** `Controllers::swimming(id)`; swimming is neither grounded nor in the air. The Avatar's state is Swimming, and its Animator plays `Swim` moving and `SwimIdle` still (both in the default humanoid's state machine). `Movement` keeps its value ("Walk", "Run"), so a script's choice is there when it leaves the water.
- **Not in the controller:** breath and drowning (a game system on `Health`, later), and swimming in any direction the camera looks (it swims flat, up and down with keys). Splashes are cosmetic, below.

## Splashes, the Water overlay and the Terrain Studio (AP1e)

- **Splashes** (`scene/src/particles/splashes.rs`, part of a host's `Particles`): a part that crosses a body of water's surface (its bottom, the middle of its box's underside, going from dry to wet or back) faster than 12 units a second up or down throws up droplets and a few puffs of foam where it crossed, more and higher the faster and wider it is; out of the water throws up less (0.4 of the strength). They're seen from how parts moved since the last frame (`World::revised_since`), so parts moved by this device's physics, by a character controller (a character's root dropping in) and by the network's smoothing all splash the same, and only parts that moved are looked at. A move of more than 10 units between two frames is a teleport, not a dive. At most 2,048 droplets and puffs at once; they fall by `Workspace.Gravity` and fade within about a second. Cosmetic only: nothing in the world changes, the server (which draws nothing) has none, and each device makes its own. The editor shows none while editing (dragging a part through water isn't a dive), only in Play. Cost: a world without water pays one cache look a frame; with water, each part that moved is read once (its `Position` and `Size`), about 0.1 µs a part in the cloud container (1,000 moving parts 0.08 to 0.15 ms a frame, 10,000 about 1.2 ms), mostly the reads themselves.
- **Rings and wakes** (same file, 2026-12-20, Paul's showcase review: object ripples, wakes, characters in water): a part through the surface (its bottom under it, its top over it) sends a ring across the water each time it has gone 0.4 of its width along it (at least 0.25 units, counted from where the last ring left), so a wading leg leaves a row of ripples and a boat a wake behind it; one bobbing up and down faster than 0.6 units a second sends one every half second; one falling in faster than 2 units a second sends a bigger one from where it went in, splash or not. Still parts, parts above or under the water and dry worlds send none. Rings are 0.2 to 8 units wide (the part's footprint), up to 0.25 high (0.3 for falling in), live 3 s (`render::WATER_RIPPLE_LIFE`), and at most 256 are kept; the frame uniform carries the 48 nearest the camera (`MAX_WATER_RIPPLES`) and water.wgsl draws them ([rendering/water.md](../rendering/water.md)). Like splashes, Play only and cosmetic.
- **The Water overlay** (Viewport > Overlays > Water, also the toolbar's overlay menu and Settings > Viewport; editor-only, saved between runs): a dot at every buoyancy sample point of each moving body, cyan with a line up as long as its push (the longest is 2 units) where water holds it up, grey where it's dry. It's read from the physics without changing it (`physics::DebugView::floats`, at most `MAX_DEBUG_FLOATS` 4,096 points; `Floats::debug_points` shares `submerged` with the step), like Contacts and Bodies.
- **Terrain Studio** (`editor/src/terrain_studio/water.rs`): the Water section has Density (`FluidDensity`) and Drag (`FluidDrag`) sliders and switches for Buoyancy ("Holds things up"), Swimmable ("Characters swim in it") and WavePhysics ("Waves move what floats"), for the flood and the painted water alike. A WaterVolume's are in its Properties.

## Aquatic Playground (AP1f)

`crates/samples/projects/aquatic`: a 40 × 24 pool, 7.5 deep, with a sand bank to walk out up; Wood, Ice, Rubber and Metal dropped in (each splashes) and Plastic hovering under the surface; a four-plank welded raft listing toward a metal crate on one side; a crate that drops from a diving tower every 8 seconds (`scripts/splash.server.lua`); a shallow river whose current carries a log; a wave pool with `WavePhysics`, where a raft rides the waves; and a mud pit (`FluidDensity` 1.6, `FluidDrag` 4, not swimmable) where Rubber, which sinks in the pool, floats. Characters spawn west of the pool. `documentation/reference/physics.md` lists it.

## Scripts

`workspace:GetWaterAt(position)` returns nil, or a table with `Instance` (the Terrain or WaterVolume), `Surface`, `Depth`, `Density`, `Current`, `Buoyancy` and `Swimmable` (`script/src/water.rs`). A Terrain's own `GetWaterLevelAt` and `IsUnderwater` (`docs/terrain.md`) still answer for that terrain alone.

## Multiplayer

The class and its defaults raised `net::PROTOCOL_VERSION` to 22, and the controllers' swimming properties to 23. The query reads only replicated properties and terrain data, so a server and its players agree on where the water is. Buoyancy runs in `physics`, which needs no renderer, so a headless server floats parts itself and sends their motion as for any part (nothing new is sent). Waves run on the game's clock, which every device takes from the server (above), so a player sees what floats on the waves the server floated it on. Swimming is the controller's, so it's predicted like the rest of a character's movement: `CharacterState` has `swimming` (bit 8 of `Moved`'s flags, so the answer stayed the same size), and a device that takes its moves again after a correction swims them the same. The server's movement checks (`ownership.rs`) count a character whose root is in swimmable water as standing (swimming isn't flying, and it falls from where it leaves the water), and let it go as fast as its `SwimSpeed` with the current.

## Tests

- `core/src/water_tests.rs`: an empty world; a volume full to its top; turned volumes (a quarter turn about X, 45° about Z); a flood only where the ground is below its level and inside the footprint; painted water and a flood at the same level giving the same depth; priority, then the higher surface; values kept sane; a hole's water all the way down; both classes having the properties.
- `script/src/water_tests.rs`: `GetWaterAt` from a script, nil above, an error for a non-Vector3.
- `core/src/water_tests.rs` also: the cache reads the water again only when a Terrain or WaterVolume changes, comes or goes, terrain painting included.
- `physics/src/buoyancy_tests.rs` (the section 8.1 criteria): a block half as dense as water settles half under (±5% in 3 s, under 0.05 a second after 5 s); densities 0.25 and 0.75 float by that share; density 2 sinks, slower than through air; density 1 hovers; a ball floats by its own volume; a 4-part welded raft floats as one part its size does (within 1% of its height); a raft tipped 15° rights itself and lists toward a welded load; an upright rod capsizes; a current carries what floats; `Buoyancy` off is the same as no water; water far away changes nothing (positions equal to the bit, no points spread); water poured onto a sleeping part lifts it, and water changing elsewhere leaves resting parts asleep; a resized part floats by its new size.
- `core/src/water/waves_tests.rs` and `water_tests.rs`: still water has no waves; the height over a point is the wave that moved there; waves stay within their reach and roll on; short waves fade on a coarse grid; with `WavePhysics` the surface is the waves on the game's clock (a point under a crest is in, above isn't); a Terrain's flood has waves.
- `physics/src/buoyancy_tests.rs` (AP1c): a raft rides the waves within 0.003 of the surface under it, and doesn't move on still water. `player/src/water_waves_tests.rs`: CPU against GPU (above). `sim/src/clock_tests.rs`: each frame moves the clock on. `net/src/smoothing_tests.rs`: every player's clock stays a moment behind the server's and never goes back, with jitter and with nothing moving.
- `physics/src/baseline_tests.rs` (`ap1b_floating_parts`, ignored, release): 200 and 1,000 parts dropped into a pool, the step and the buoyancy in it.
- `character/src/tests/swim.rs` (AP1d): walking down a beach into water deeper than the chest it swims, floating with its feet within 0.05 of its line; Crouch dives to the bottom without crouching and Jump brings it back up in under 40 frames; Jump at the surface leaps the jump's height and it falls back in without a landing; it walks out up the bank onto the land; a fall from 30 units into water 10 deep stops before the bottom and never lands; water with `Swimmable` off is walked through along the bottom; a current carries a swimmer; a swimmer's steps taken again from its state end where they did. `player/src/humanoid_tests.rs`: the Avatar goes from Running to Swimming. `net/src/swim_tests.rs`: under 75 ms each way, 10 ms jitter and 2% loss, a player walks in, dives, surfaces and swims out with `CharacterAuthority` Client and Server: never flagged or corrected, and the device and server agree within 0.05 at the end.
- `scene/src/particles/splash_tests.rs` (AP1e): a part dropped in splashes near where it went in, and the droplets are gone within 1.5 s; a slow one and a teleport don't splash; leaping out splashes less than diving in; no water, or splashes off, makes none. What wades through the water leaves rings behind it on the surface; what lies still in it or moves above it sends none; something falling in sends a big ring from where it went in; a dry world has none.
- `physics/src/buoyancy_tests.rs` (AP1e): the overlay's points of a floating part push up its weight at rest (within 2%), and looking at them changes nothing. `editor/src/play/tests.rs`: `the_water_overlay_draws_where_water_holds_a_part_up`.
- `player/src/aquatic_tests.rs` (AP1f): the sample, run through the frame loop's order on the game's clock: each float by its share (Wood within 0.15, Ice within 0.2 of where its density puts it), Plastic where it started, Metal and Rubber on the floor, the raft lower on its loaded side, the dropped crate splashes and floats, the log carried more than 10 units, Rubber floating in the mud, the wave raft moving more than 0.2 units, and the crate back on its tower.
- `scene/src/terrain_water.rs` (`volume_tests`): a WaterVolume (even with Shape Ball) drawn once, on the water grid at its box, with its own look; not drawn when fully see-through.
