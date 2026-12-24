---
title: "ADR-0060: The climate drives the Weather and Season by writing their properties"
type: adr
adr: 60
adr_status: Accepted
date: 2026-12-06
supersedes:
superseded_by:
affects: [core, sim, script, editor, scene, render]
source: [crates/core/src/climate.rs, crates/core/src/climate/model.rs, crates/sim/src/steps.rs, crates/script/src/climate.rs, crates/editor/src/climate_inspector.rs]
docs: [docs/rendering/climate.md, docs/rendering/weather.md, docs/rendering/seasons.md]
tags: [adr, weather, seasons, climate]
---

# ADR-0060: The climate drives the Weather and Season by writing their properties

- **Status:** Accepted (Paul's temperature-driven seasons brief of 2026-12-06; the plan doc was shared before stage 1)
- **Date:** 2026-12-06
- **Affected systems:** core, sim, script, editor; scene and render from stage 2 (the snow's open and canopy shares)

## Context and problem

Weather (rain, snow, wetness, cover, depth) and the Season (leaf colour and drop) were set by hand and never changed over game time; nothing had a calendar or a temperature. Paul asked for seasons with temperature curves, seeded storms whose rain, sleet or snow follows the temperature, snow that builds and melts, and leaves that turn, fall and grow back, configurable from the inspector and Luau. Footprints, deep-snow deformation, snow slowdown, footstep sounds, scripts' `GetWeatherAt`, replication and the renderer all already read the Weather and Season.

## Considered alternatives

| Option | For | Against |
|---|---|---|
| A climate state the renderer and other systems read directly | No property writes | Every reader (shaders, prints, footsteps, scripts, net) learns a second source; the server has no renderer |
| A `Climate` that writes the existing Weather and Season properties (and its own read-only outputs) | One path from data to pixels; scripts, replication and the inspector see every value; the other systems need nothing new | Writes each frame need rate limiting; values a user set by hand on the Weather are overwritten during Play |
| A script-side system (Luau) | Easy to change | Not deterministic across hosts' frame rates without care; slow to replay a year; no editor preview |

## Decision

`core::climate` holds the model as pure functions of the config, the seed and the time (calendar, temperature, storm schedule). `sim`'s `climate` step runs it on every host but a device following a server and writes the Weather (`Precipitation`, `Intensity`, `Wetness`, `SnowCover`, a 2-second `TransitionTime`), the Season (`Season`, `Progress`), `Lighting.ClockTime`, the Clouds and optionally `GlobalWind`, and the Climate's outputs, only when a value changed by more than a small step. Integrals (snow depth, wetness, leaf state; later stages) step in fixed game-time steps so a seed gives the same year at any frame rate.

## Consequences

- The clock (2026-12-24, `climate/clock.rs`): the Climate also writes the sun's season (Lighting's `SunDeclination`, or its `Date` for the Geographic sun) and runs daytime and night at their own pace, the same way: properties the renderer already reads, rate-limited writes, nothing new for the other systems.
- During Play the Weather and Season follow the Climate; a world that wants them by hand switches the Climate off (`Enabled`) or leaves it out.
- `Enum.Precipitation` gains Sleet, which every reader of `WeatherTarget` handles (rain and snowfall both above 0).
- Forecasts (`GetForecast`), the editor's Preview Day and the running game agree, as all three call the same functions.
- Stage 2: the ground's memory (`climate/ground.rs`) is stepped every quarter game hour from bare and dry two years (at most 400 days) before the day, so a jump replays at most that many steps and agrees with a steady run once a summer has cleared the snow and dried the ground. The snow's depth reaches the shaders as the Weather's thickness plus two shares (open, under a whole canopy) in `Frame::climate`, not a new per-cell channel: one depth pair for the world, with the canopy's from the weather field as before.
- Stage 3: the leaves' year steps with the ground and reaches the renderer through the Season (new values used when its `FollowsCalendar` is off, so the calendar look stays for worlds without a Climate). A species' timing is a material value (`season_shift`) packed beside evergreen, not a per-item one, so the motion pass (no material) can't know it: a shifted species turns early or late but drops its leaves with the rest.
- Stage 4: shelter from the wind is one value a cell of the weather field round the camera (rays cast upwind at three heights; how much of the wind is kept off and up to what height), not a wind flow: no eddies, speed-up round corners or funnelling. It rides in the `weather_field` buffer after the far field, so the wind alone now keeps the sky grid and field going, and the shadow pass binds the field. Everything the wind moves reads it: plants and grass in the shaders (`wind_open`), the ray traced bent copies per item on the CPU, rain, snow, particles and leaves in the scene, and WindAffected parts by rays of their own in physics with the same reach.
- A storm's start depends on the 21 days before it (`STORM_LOOKBACK`); a chain of storms longer than that could start differently depending on the day asked. Accepted: in practice dry spells break chains long before.

## Implementation references

- `crates/core/src/climate.rs`, `climate/model.rs`, `climate/biomes.rs`, `climate/ground.rs`, `climate/leaves.rs`, `climate_tests.rs`, `climate/ground_tests.rs`
- `crates/core/src/weather.rs` (`weather_under`, `DEFAULT_SNOW_SHARES`), `crates/render/src/lighting.wgsl` (`weather_open_shares`), `crates/scene/src/weather.rs`, `crates/scene/src/weather/leaves.rs`, `crates/scene/src/season.rs`
- `crates/sim/src/steps.rs` (`climate`), `crates/sim/src/golden.rs`
- `crates/script/src/climate.rs`, `crates/editor/src/climate_inspector.rs`
