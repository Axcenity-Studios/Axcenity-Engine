---
description: "Inside Lighting: the sky is drawn as sunlight scattered by air in place of the sky colors: blue by day, red and orange toward sunset, dark and starry at night as ClockTime goes round."
---

# Atmosphere

```luau
Instance.new("Atmosphere")
```

Inside Lighting: the sky is drawn as sunlight scattered by air in place of the sky colors: blue by day, red and orange toward sunset, dark and starry at night as ClockTime goes round. The air also colors the sun's light and lights and is reflected by parts. Far parts fade into its fog, the sky's color around the horizon, thickest low down; at Ultra graphics the fog shows the sun's shadows (sun shafts) and lamps' light. Lighting's own FogStart and FogEnd aren't used while it's there. A SkyImage is still drawn in its place, but the sun's light is colored by the air.

It also has every member of [Instance](Instance.md).

### Properties

#### Density

```luau
Atmosphere.Density: number
```

How thick the air is, from 0 (none: a black sky and a white sun, and no fog) to 1. 0.395 is Earth's: its fog hides half of what's 500 units away at ground level.

#### Offset

```luau
Atmosphere.Offset: number
```

How high above the ground the sky is seen from, from 0 to 1 (one height of the air up, where the sky above darkens). The fog is thickest at the bottom of the air and thins with height, every 50 units by about a third; Offset lifts the world above that bottom (by 250 units at 1), so the fog thins.

#### Color

```luau
Atmosphere.Color: Color
```

Tints the whole sky. The default gray leaves it as the air scatters it.

#### Decay

```luau
Atmosphere.Decay: Color
```

Tints the sky away from the sun. The default blue-gray leaves it as the air scatters it.

#### Glare

```luau
Atmosphere.Glare: number
```

Brightens the glow around the sun, from 0 to 10, and tightens its glow in the fog.

#### Haze

```luau
Atmosphere.Haze: number
```

Adds dust and haze to the air, from 0 to 10: a paler horizon, a wider glow around the sun, a dimmer, redder sun, and thicker fog (1 + Haze times as thick).

```lua
local atmosphere = game.Lighting.Atmosphere
atmosphere.Haze = 2
atmosphere.Density = 0.4
```

#### AerialPerspective

```luau
Atmosphere.AerialPerspective: number
```

How thick the air between the camera and what it sees is, from 0 (none) to 10: far things fade into the sky's own colors, bluer and paler the further they are, until they melt into the sky behind them; under overcast clouds they fade into gray. 0.5 by default.

#### NightGlow

```luau
Atmosphere.NightGlow: Color
```

Light from a town or a lit shore below, cast up onto the air low in the sky round the horizon (light pollution): the color at the horizon, fading out about 7 degrees up. Black (the default) adds none. At night a dim warm gray lifts the horizon, so far buildings stand out dark against it and the sea's horizon melts into the sky.

#### SunsetWarmth

```luau
Atmosphere.SunsetWarmth: number
```

How deep the sun's color and the sky round it go as the sun nears the horizon, from 0 (a white sun at any height) to 2 (a deep red one); 1, the default, is as the air makes them. The sun is as bright either way.

#### SunsetTint

```luau
Atmosphere.SunsetTint: Color
```

Tints the sun's light as it sets: none while it stands over 30 degrees up, all of it from about 6 degrees down to the horizon. White (the default) leaves it as it is.

#### FogDensity

```luau
Atmosphere.FogDensity: number
```

How many times thicker the height fog is than Density and Haze make it, from 0 (no fog, the sky kept) to 100, leaving the sky and the sun's color as they are. 1 by default.

#### FogHeight

```luau
Atmosphere.FogHeight: number
```

The height in units (world Y) at and below which the fog is thickest; above it, it thins by FogFalloff. Offset lowers it further, by up to 250 units. 0 by default.

#### FogFalloff

```luau
Atmosphere.FogFalloff: number
```

How many units above FogHeight the fog thins by about two thirds (e): small values keep it low to the ground as a mist, large ones spread it up the sky. 50 by default, at least 0.1.

#### FogStart

```luau
Atmosphere.FogStart: number
```

How many units from the camera the fog starts: nearer is clear of it, so the foreground keeps its contrast. 0 by default.

