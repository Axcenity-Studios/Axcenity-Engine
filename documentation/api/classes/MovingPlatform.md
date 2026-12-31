---
description: "Inside a part: moves the part (and the parts welded to it) from where it stands to its End and back during Play, at Speed, waiting Wait seconds at each end."
---

# MovingPlatform

```luau
Instance.new("MovingPlatform")
```

Inside a part: moves the part (and the parts welded to it) from where it stands to its End and back during Play, at Speed, waiting Wait seconds at each end. The server moves it, so every player sees the same, and characters standing on it ride along, even through a slow frame. The End part is hidden during Play. Insert > Moving Platform makes a platform and a see-through End to drag where it should go.

It also has every member of [Instance](Instance.md).

### Properties

#### Enabled

```luau
MovingPlatform.Enabled: boolean
```

Off: its part stays where it is.

#### End

```luau
MovingPlatform.End: Instance?
```

The part marking the other end: the platform's middle goes to where this part's middle is when the game starts, and back. The End is hidden during Play.

#### Speed

```luau
MovingPlatform.Speed: number
```

How fast it moves, in units a second.

#### Wait

```luau
MovingPlatform.Wait: number
```

Seconds it waits at each end before going back.

