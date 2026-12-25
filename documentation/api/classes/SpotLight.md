---
description: "A light that shines in a cone from just above its parent part."
---

# SpotLight

```luau
Instance.new("SpotLight")
```

A light that shines in a cone from just above its parent part. Anywhere else it needs no part: it shines from its own Position, its Direction turned by its Orientation, and the editor shows it as an icon you can drag.

It also has every member of [Instance](Instance.md).

### Properties

#### Enabled

```luau
SpotLight.Enabled: boolean
```

If false, the light is off.

#### Color

```luau
SpotLight.Color: Color
```

The light's color.

#### Brightness

```luau
SpotLight.Brightness: number
```

How bright the light is, when Lighting's LightUnits is Artistic (the default). 1 is a modest lamp next to the sun's 3, far brighter than a real one.

#### Lumens

```luau
SpotLight.Lumens: number
```

How much light it gives off in lumens (counted as the point light its cone is cut from, so a narrower cone is no brighter), used in place of Brightness when Lighting's LightUnits is Physical. A 60 watt bulb is about 800.

#### Temperature

```luau
SpotLight.Temperature: number
```

Its color temperature in kelvin, tinting Color: 6500 (the default) is white, lower is warmer (a household bulb is about 2700, a candle 1900), higher is cooler (a clear sky is over 10000). Kept from 1000 to 20000.

#### SitsOnPart

```luau
SpotLight.SitsOnPart: boolean
```

Inside a part: true (the default), it shines from just above the part; false, from its own Position and Orientation, an offset on the part as an Attachment's, so it keeps its place there and moves with the part. Unused when it isn't in a part.

#### Range

```luau
SpotLight.Range: number
```

How far the light reaches, in units.

#### Angle

```luau
SpotLight.Angle: number
```

The full width of the cone, in degrees.

#### ConeSoftness

```luau
SpotLight.ConeSoftness: number
```

How much of the cone, from its edge in, fades out: 0 is a hard edge, 1 fades all the way from the middle. 0.2 (the default) fades the outer fifth. The editor's inner cone handle shows where the fade starts.

#### Direction

```luau
SpotLight.Direction: Vector3
```

The way the beam points, relative to the parent part (or to its own Orientation when it isn't in a part).

#### Shadows

```luau
SpotLight.Shadows: boolean
```

If true, parts in the beam cast shadows. Only the few spot lights nearest the camera do, as the graphics settings allow.

#### ShadowStart

```luau
SpotLight.ShadowStart: number
```

Units from the light before anything casts its shadows, every way, in both shadow maps and ray traced shadows. Set it to the size of a fixture the light sits inside, such as a lantern's frame, so the fixture doesn't throw its own shadow across the room. 0 (the default) keeps nothing out but the light's own part, if it's in one.

#### SourceRadius

```luau
SpotLight.SourceRadius: number
```

How big the light's bulb is: its radius in units. 0 (the default) shines from a single point. Bigger spreads shiny surfaces' highlights into the bulb's round reflection, softens ray traced shadows' edges (where the graphics settings have soft shadows) and wraps its light a little round what it shines on.

#### Position

```luau
SpotLight.Position: Vector3
```

Where it is in the world when it isn't inside a part, in units. Inside a part it works from the part and this isn't used.

#### Orientation

```luau
SpotLight.Orientation: Vector3
```

How it's turned when it isn't inside a part, in degrees, as a part's Orientation. Inside a part it turns with the part.

#### Locked

```luau
SpotLight.Locked: boolean
```

If true, the editor's viewport can't select or change it, and the building tools leave it alone. It has no effect in a running game.

