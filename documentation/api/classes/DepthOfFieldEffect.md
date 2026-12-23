---
description: "Inside Lighting: blurs what's nearer or farther than the distance in focus, as a camera's lens does: sharp from FocusDistance - InFocusRadius to FocusDistance + InFocusRadius units away, blurring toward the camera by NearIntensity and away from it by FarIntensity."
---

# DepthOfFieldEffect

```luau
Instance.new("DepthOfFieldEffect")
```

Inside Lighting: blurs what's nearer or farther than the distance in focus, as a camera's lens does: sharp from FocusDistance - InFocusRadius to FocusDistance + InFocusRadius units away, blurring toward the camera by NearIntensity and away from it by FarIntensity. The first enabled one in Lighting is used. The player's graphics settings choose how finely it's drawn (UserGameSettings.DepthOfField); it's off at Low.

It also has every member of [Instance](Instance.md).

### Properties

#### Enabled

```luau
DepthOfFieldEffect.Enabled: boolean
```

Whether it blurs anything. Off (or with no DepthOfFieldEffect in Lighting) it costs nothing.

#### FocusDistance

```luau
DepthOfFieldEffect.FocusDistance: number
```

How far from the camera, in units, the middle of what's sharp is (20 by default). Not used while AutoFocus is on.

#### InFocusRadius

```luau
DepthOfFieldEffect.InFocusRadius: number
```

How far either side of FocusDistance stays sharp, in units (10 by default).

#### NearIntensity

```luau
DepthOfFieldEffect.NearIntensity: number
```

How blurred what's nearer than the sharp range gets, from 0 (not at all) to 1, growing toward the camera. 0.75 by default.

#### FarIntensity

```luau
DepthOfFieldEffect.FarIntensity: number
```

How blurred what's farther than the sharp range gets, from 0 (not at all) to 1, reached at twice the sharp range's far edge, the sky included. 0.75 by default.

#### ApertureBlades

```luau
DepthOfFieldEffect.ApertureBlades: number
```

The shape a small bright light takes when it's blurred (bokeh), as a real lens's iris makes it: 0 round, or the number of blades, 3 to 12 (6 draws hexagons). 0 by default.

#### BladeRotation

```luau
DepthOfFieldEffect.BladeRotation: number
```

How far the ApertureBlades' shape is turned, in degrees. 0 by default.

#### AutoFocus

```luau
DepthOfFieldEffect.AutoFocus: boolean
```

If true, the camera focuses by itself on whatever is in the middle of the view, easing to it in a fraction of a second as a real camera's focus does, and FocusDistance isn't used. InFocusRadius and the intensities still say how much stays sharp around it. False by default.

