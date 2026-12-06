---
description: "Inside Lighting: the sun and bright lamps leave a row of tinted ghosts and a halo ring mirrored across the middle of the picture, as light bouncing inside a camera's lens does, and can light up smudges on the lens (Dirt)."
---

# LensFlareEffect

```luau
Instance.new("LensFlareEffect")
```

Inside Lighting: the sun and bright lamps leave a row of tinted ghosts and a halo ring mirrored across the middle of the picture, as light bouncing inside a camera's lens does, and can light up smudges on the lens (Dirt). Drawn from the bloom, so it shows only with bloom on and only around what's brighter than the bloom's threshold. The first enabled one in Lighting is used; off at Low graphics (UserGameSettings.LensFlare).

It also has every member of [Instance](Instance.md).

### Properties

#### Enabled

```luau
LensFlareEffect.Enabled: boolean
```

Whether it's drawn. Off (or with no LensFlareEffect in Lighting) it costs nothing.

#### Intensity

```luau
LensFlareEffect.Intensity: number
```

How bright the ghosts and halo are, from 0 (none) to 1 (strong). 0.3 by default.

#### Dirt

```luau
LensFlareEffect.Dirt: number
```

How brightly smudges on the lens light up around bright lights, from 0 (a clean lens) to 1. 0 by default.

