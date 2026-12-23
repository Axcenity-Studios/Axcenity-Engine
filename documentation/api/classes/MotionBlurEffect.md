---
description: "Inside Lighting: streaks what moves across the view along its motion, as a camera's shutter does: parts that move, posed characters, and everything when the camera moves (CameraBlur 0 streaks only what moves in the world)."
---

# MotionBlurEffect

```luau
Instance.new("MotionBlurEffect")
```

Inside Lighting: streaks what moves across the view along its motion, as a camera's shutter does: parts that move, posed characters, and everything when the camera moves (CameraBlur 0 streaks only what moves in the world). What moves with the camera stays sharp. The first enabled one in Lighting is used. The player's graphics settings choose how finely it's drawn (UserGameSettings.MotionBlur); it's off at Low.

It also has every member of [Instance](Instance.md).

### Properties

#### Enabled

```luau
MotionBlurEffect.Enabled: boolean
```

Whether it's drawn. Off (or with no MotionBlurEffect in Lighting) it costs nothing.

#### Intensity

```luau
MotionBlurEffect.Intensity: number
```

How much of the way something moved across the view in a frame it streaks over, from 0 (none) to 1 (all of it, a shutter open the whole frame). 0.5 by default. Streaks are at most 1/18 of the view's height long.

#### CameraBlur

```luau
MotionBlurEffect.CameraBlur: number
```

How much the camera's own turning and moving streaks the view, from 0 to 1 (the default). At 0 only what moves in the world streaks (moving parts, characters, vehicles, plants in the wind), and the world stays sharp however fast the view turns, as many games offer for players who find full motion blur too much. Something the camera follows, or that moves with it, such as a held tool, stays sharp at any setting.

