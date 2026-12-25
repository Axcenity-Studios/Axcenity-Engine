---
description: "A light that shines from a rectangle Width by Height units, out of its front only, like a window or a softbox: on the side of its parent part its Direction points out of, or anywhere else from its own Position, turned by its Orientation (the editor shows it as an icon you can drag)."
---

# RectLight

```luau
Instance.new("RectLight")
```

A light that shines from a rectangle Width by Height units, out of its front only, like a window or a softbox: on the side of its parent part its Direction points out of, or anywhere else from its own Position, turned by its Orientation (the editor shows it as an icon you can drag).

It also has every member of [Instance](Instance.md).

### Properties

#### Enabled

```luau
RectLight.Enabled: boolean
```

If false, the light is off.

#### Color

```luau
RectLight.Color: Color
```

The light's color.

#### Brightness

```luau
RectLight.Brightness: number
```

How bright the light is, when Lighting's LightUnits is Artistic (the default). 1 is a modest lamp next to the sun's 3, far brighter than a real one. From afar it lights as a PointLight of the same Brightness does; up close its light is spread over its whole rectangle, so a bigger one is gentler near it, as a window is, and shiny surfaces reflect its whole shape.

#### Lumens

```luau
RectLight.Lumens: number
```

How much light it gives off in lumens (all out of its front), used in place of Brightness when Lighting's LightUnits is Physical. A 60 watt bulb is about 800.

#### Temperature

```luau
RectLight.Temperature: number
```

Its color temperature in kelvin, tinting Color: 6500 (the default) is white, lower is warmer (a household bulb is about 2700, a candle 1900), higher is cooler (a clear sky is over 10000). Kept from 1000 to 20000.

#### SitsOnPart

```luau
RectLight.SitsOnPart: boolean
```

Inside a part: true (the default), it shines from just above the part (from the face it looks out of); false, from its own Position and Orientation, an offset on the part as an Attachment's, so it keeps its place there and moves with the part. Unused when it isn't in a part.

#### Range

```luau
RectLight.Range: number
```

How far the light reaches, in units.

#### Width

```luau
RectLight.Width: number
```

How wide the rectangle the light shines from is, in units.

#### Height

```luau
RectLight.Height: number
```

How tall the rectangle the light shines from is, in units.

#### Direction

```luau
RectLight.Direction: Vector3
```

The way the rectangle's front faces, relative to the parent part (or to its own Orientation when it isn't in a part).

#### Shadows

```luau
RectLight.Shadows: boolean
```

If true, parts in front of it cast shadows. Only the few lights nearest the camera do, as the graphics settings allow.

#### ShadowStart

```luau
RectLight.ShadowStart: number
```

Units from the light before anything casts its shadows, every way, in both shadow maps and ray traced shadows. Set it to the size of a fixture the light sits inside, such as a lantern's frame, so the fixture doesn't throw its own shadow across the room. 0 (the default) keeps nothing out but the light's own part, if it's in one.

#### Position

```luau
RectLight.Position: Vector3
```

Where it is in the world when it isn't inside a part, in units. Inside a part it works from the part and this isn't used.

#### Orientation

```luau
RectLight.Orientation: Vector3
```

How it's turned when it isn't inside a part, in degrees, as a part's Orientation. Inside a part it turns with the part.

#### Locked

```luau
RectLight.Locked: boolean
```

If true, the editor's viewport can't select or change it, and the building tools leave it alone. It has no effect in a running game.

