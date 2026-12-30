---
description: "The service for the world's lighting."
---

# Lighting

```luau
game.Lighting
```

The service for the world's lighting. It sets sun shadows, the sky colors that metal parts reflect, and post-processing (exposure, tone mapping and bloom).

It also has every member of [Instance](Instance.md).

### Properties

#### ShadowsEnabled

```luau
Lighting.ShadowsEnabled: boolean
```

If false, the sun casts no shadows. Turn this off on low-end machines.

#### ShadowDistance

```luau
Lighting.ShadowDistance: number
```

How far from the camera sun shadows reach, in units. Shorter distances give sharper shadows.

#### ShadowSoftness

```luau
Lighting.ShadowSoftness: number
```

How soft shadow edges are, from 0 (crisp) to 1 (very soft). Edges stay sharp where a part touches what it shades and soften further away, like real shadows.

#### AmbientOcclusionIntensity

```luau
Lighting.AmbientOcclusionIntensity: number
```

How strongly ambient occlusion darkens the ambient and sky light in corners and creases between parts, from 0 (not at all) to 2. 1 is normal. It's drawn only where the player's graphics settings turn ambient occlusion on, and never darkens sunlight, lamps or glowing parts.

#### SkyTopColor

```luau
Lighting.SkyTopColor: Color
```

The sky's color straight up.

#### SkyHorizonColor

```luau
Lighting.SkyHorizonColor: Color
```

The sky's color at the horizon.

#### GroundColor

```luau
Lighting.GroundColor: Color
```

The color of the ground below the horizon, as the sky and reflections see it.

#### GroundFromWorld

```luau
Lighting.GroundFromWorld: boolean
```

If true, the light bounced up off the ground comes from the ground round the camera, what's really drawn there (grass, a road, sand), instead of GroundColor, so a wall in the shade over a lawn is lit as brightly and warmly as the lawn makes it. It changes over a couple of seconds as the camera moves from one ground to another. It needs SkyOcclusion's grid round the camera; without it, or until enough of the ground is known, GroundColor is used. Off for worlds made before it; new projects turn it on.

#### RoomBounce

```luau
Lighting.RoomBounce: boolean
```

If true (the default), the daylight that comes into a room through its windows and doors, and the light of the lamps in it, bounces round the room off its walls, floor and ceiling, as bright and as coloured as they're drawn, so a room with a window isn't black inside with ray traced GI off. It's worked out on SkyOcclusion's grid round the camera; ray traced GI and light probe volumes light a room in its place where they're on. Turn it off for the older, darker rooms.

#### EnvironmentIntensity

```luau
Lighting.EnvironmentIntensity: number
```

How strongly the sky lights and is reflected by parts. 0 turns it off.

#### SkyOcclusion

```luau
Lighting.SkyOcclusion: boolean
```

If true (the default), the sky's light is dimmed under roofs and floors, so rooms are darker than the open street instead of lit as if they had no ceiling. Lit rooms still get their light from lamps, light probe volumes and ray traced GI. Turn it off for the older look.

#### SkyImage

```luau
Lighting.SkyImage: string
```

A picture of the whole sky, such as "assets/sky/noon.hdr", shown behind the world and reflected by parts in place of the sky colors, with its light on everything. A Radiance .hdr file keeps the sun brighter than white; a PNG or JPEG also works. It wraps once around the world, its middle toward -Z and top straight up. Empty for the sky colors. Only drawn where the player's graphics settings have reflection quality above Low.

#### FogColor

```luau
Lighting.FogColor: Color
```

The color far things fade into with distance fog (FogStart to FogEnd). Not used while Lighting has an Atmosphere, whose fog takes the sky's color.

#### FogStart

```luau
Lighting.FogStart: number
```

How many units from the camera distance fog starts. Nearer is clear.

#### FogEnd

```luau
Lighting.FogEnd: number
```

How many units from the camera everything is FogColor, including the sky. The default, 100000, is further than anything is seen, so there's no fog. An Atmosphere's fog takes its place.

#### PostProcessingEnabled

```luau
Lighting.PostProcessingEnabled: boolean
```

If false, the scene is drawn with no tone mapping or bloom.

#### Exposure

```luau
Lighting.Exposure: number
```

Brightens or darkens the whole image before tone mapping. 1 is neutral. Not used while AutoExposure is on.

#### AutoExposure

```luau
Lighting.AutoExposure: boolean
```

If true, the picture brightens in the dark and darkens in bright light, as an eye does. New projects start with it on; worlds saved without it keep it off.

#### ExposureCompensation

```luau
Lighting.ExposureCompensation: number
```

With AutoExposure on: stops added to the exposure it picks. 1 is twice as bright, -1 half (0 by default).

#### MinExposure

```luau
Lighting.MinExposure: number
```

With AutoExposure on: how far it may darken a bright scene, in stops (-2 by default; 0 never darkens).

#### MaxExposure

```luau
Lighting.MaxExposure: number
```

With AutoExposure on: how far it may brighten a dark scene, in stops (2 by default; 0 never brightens).

#### ExposureAdaptationSpeed

```luau
Lighting.ExposureAdaptationSpeed: number
```

With AutoExposure on: how quickly it follows a change of light. 1 adapts mostly in a second; higher is faster (1.5 by default).

#### ExposureBrightenSpeed

```luau
Lighting.ExposureBrightenSpeed: number
```

With AutoExposure on: how quickly it brightens when the light falls (walking from a bright street into a forest or a room), in the same measure as ExposureAdaptationSpeed. 0 (the default) brightens at ExposureAdaptationSpeed; lower is slower, as an eye adapts to the dark.

#### ExposureDarkKeep

```luau
Lighting.ExposureDarkKeep: number
```

With AutoExposure on: the share of a dark scene's darkness it keeps, 0 to 1. 0 (the default) brightens every dark scene to the same level; 0.5 brightens a scene two stops too dark by one, so rooms and deep forest stay darker than the open street.

#### LocalExposure

```luau
Lighting.LocalExposure: number
```

With AutoExposure on: how much of the gap between the picture's bright and dark areas it evens out, 0 to 1, as an eye or a camera's local tone mapping does. 0 (the default) exposes the whole picture alike; 0.5 brings an area four stops brighter than the picture's mean two stops down and one four stops darker two stops up, each keeping its own detail, so bright snow beside a dark wood at night shows both.

#### AutoWhiteBalance

```luau
Lighting.AutoWhiteBalance: boolean
```

With AutoExposure on: indoors, takes out some of the lamps' and the daylight's warmth or blue, as eyes and cameras adapt to the light they're in, so a white wall under a warm evening lamp looks warm white instead of orange. Only the warm-to-cool shift is metered (a green lawn or a red sofa doesn't count), from the parts of the picture near its usual brightness, at most 1.5 stops either way, and eased at ExposureAdaptationSpeed. It works only where RoomBounce finds the room the camera is in: outdoors, shade stays blue and a sunset gold. WhiteBalanceStrength says how much. Off for worlds made before it.

#### WhiteBalanceStrength

```luau
Lighting.WhiteBalanceStrength: number
```

With AutoWhiteBalance on: how much of the light's warmth or blue it takes out indoors, 0 (none) to 1 (all, up to 1.5 stops either way). Low values keep the blue of shade and the gold of sunset, gentler; 0.5 is the default.

#### ToneMapping

```luau
Lighting.ToneMapping: EnumToneMapping | "Classic" | "Neutral" | "Filmic" | "AgX"
```

The curve that turns bright light into colors a screen can show. Classic (worlds made before it existed) keeps colors under 0.6 as they are and flattens brighter ones; Neutral (new worlds) keeps colors close to how they were picked and rolls highlights off without changing their hue; Filmic adds contrast for a cinematic look; AgX (as in Blender) is gentler over a wider range of light and takes very bright colors toward white instead of neon or clipped.

#### BloomEnabled

```luau
Lighting.BloomEnabled: boolean
```

If false, bright parts don't glow.

#### BloomIntensity

```luau
Lighting.BloomIntensity: number
```

How strong the glow around bright parts is.

#### BloomThreshold

```luau
Lighting.BloomThreshold: number
```

How bright a pixel must be before it glows.

#### ClockTime

```luau
Lighting.ClockTime: number
```

The time of day in hours, from 0 to 24 (25 becomes 1). The sun rises due east at 6, is highest at 12 and sets due west at 18; the moon, opposite it, lights the night, when the stars come out. Worlds made before it existed start at about 10.27, where their sun always was.

#### GeographicLatitude

```luau
Lighting.GeographicLatitude: number
```

How far north of the equator the world is, in degrees (negative is south). The noon sun stands this far from straight up, toward +Z north of the equator.

#### SunMode

```luau
Lighting.SunMode: EnumSunMode | "Simple" | "Geographic"
```

How the sun is placed. Simple (the default): an equinox day, rising due east at 6 and setting due west at 18, from ClockTime and GeographicLatitude only. Geographic: the real sun for Date, ClockTime on the TimeZone's clock, GeographicLatitude and GeographicLongitude (NOAA's solar calculator), with north NorthOffset degrees from -Z.

#### Moonlight

```luau
Lighting.Moonlight: EnumMoonlight | "Bright" | "Natural" | "Moonless"
```

How bright the night is. Bright (the default, as worlds made before it had): a strong full moon, a twentieth of the sun, so automatic exposure makes a moonlit night look like a dim day. Natural (new projects): a full moon about nine stops under the sun, so night reads as night, dusk falls over about 45 minutes after sunset, and lamps and lit windows win. Moonless: no moon, only a faint starlit sky, so it's near black outdoors and a player needs lamps or a flashlight to move about. The moon is always full and opposite the sun.

#### GeographicLongitude

```luau
Lighting.GeographicLongitude: number
```

How far east of Greenwich the world is, in degrees (negative is west). Used when SunMode is Geographic.

#### Date

```luau
Lighting.Date: string
```

The day the sun is worked out for, as "YYYY-MM-DD" (such as "2026-06-21"). Used when SunMode is Geographic; a date that doesn't read counts as 2026-03-20.

#### TimeZone

```luau
Lighting.TimeZone: number
```

How many hours ClockTime is ahead of UTC (New York in winter is -5, in summer -4). Used when SunMode is Geographic.

#### NorthOffset

```luau
Lighting.NorthOffset: number
```

Which way north is: degrees from -Z, clockwise seen from above (90 puts north along +X). Used when SunMode is Geographic.

#### SunDeclination

```luau
Lighting.SunDeclination: number
```

How far north of the equator the sun stands, in degrees, when SunMode is Simple: 0 (the default) is the equinox day, rising at 6 and setting at 18; about +23.4 is June's, when north of the equator days are longer and the noon sun higher. A Climate with SeasonalDaylight sets it as the year goes.

#### LightUnits

```luau
Lighting.LightUnits: EnumLightUnits | "Artistic" | "Physical"
```

How lights are set. Artistic (the default): lamps by Brightness and the sun at its own strength. Physical: lamps by Lumens and the sun by SunIlluminance, so the editor's Illuminance view reads true lux everywhere, and a lamp is as dim next to the sun as a real one (use the camera's exposure indoors).

#### SunIlluminance

```luau
Lighting.SunIlluminance: number
```

The sun's light overhead on a clear day, in lux, when LightUnits is Physical: 100000 (the default) is a high summer sun and draws the sun as Artistic does.

### Functions

#### TransitionToPreset

```luau
Lighting:TransitionToPreset(name: string, seconds: number?, clock: string?): ()
```

Eases the sky and the weather from how they are now to the environment preset `name` over `seconds` (0 if left out: at once, before the call returns), slowly at both ends. A preset is a built-in ("Clear", "Evening", "Overcast", "Storm", "SnowDay" or "SnowNight") or one of the project's own, `assets/environments/<name>.environment.json`, saved from the editor's Properties panel. It sets what the preset holds of Lighting (ClockTime, Exposure), its Atmosphere, Clouds, Weather and ColorCorrectionEffect, and the World's GlobalWind, and leaves everything else alone; values for something Lighting hasn't got (no Clouds, say) are skipped with a warning. Numbers, colors and the wind go straight there; rain turning to snow stops falling half way and starts again as snow. `clock` says which way ClockTime turns: "Shortest" (the default; 22 to 2 goes through midnight), "Forward" (as time passes) or "Backward". One transition runs at a time: calling it again takes over from where the world is at that moment, and StopPresetTransition leaves it there. A playing Sequence's keys win over it. The Weather still eases toward its own properties by its TransitionTime, so set that to 0 for rain and snow to follow the transition exactly. Call it from a Script for every player to see it. An unknown preset is an error.

```lua
local Lighting = game:GetService("Lighting")
-- A storm rolls in over half a minute, then clears.
Lighting:TransitionToPreset("Storm", 30)
task.wait(90)
Lighting:TransitionToPreset("Clear", 60)
```

#### StopPresetTransition

```luau
Lighting:StopPresetTransition(): ()
```

Stops the transition TransitionToPreset started, leaving the sky and the weather where they've got to. Does nothing when none is under way.

