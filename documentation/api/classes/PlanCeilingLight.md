---
description: "Inside a FloorPlan: a light on the ceiling over Point (a Flush drum with a frosted diffuser, or a Pendant's bowl shade on its rod, Kind), shining a real, warm light when its Switch says it's on."
---

# PlanCeilingLight

```luau
Instance.new("PlanCeilingLight")
```

Inside a FloorPlan: a light on the ceiling over Point (a Flush drum with a frosted diffuser, or a Pendant's bowl shade on its rod, Kind), shining a real, warm light when its Switch says it's on. It hangs under its room's ceiling, or with none under the floor of the level above or the roof (at its walls' top), or under its own Height. Its parts and light are made again on every device whenever the plan changes, and at dusk and dawn, and are never saved.

It also has every member of [Instance](Instance.md).

### Properties

#### Point

```luau
PlanCeilingLight.Point: Vector2
```

Where it is on the plan, inside a room.

#### Kind

```luau
PlanCeilingLight.Kind: any
```

What it is (`PlanCeilingLightKind`): Flush (the default: a drum 33 cm across against the ceiling, a frosted diffuser in two metal bands) or Pendant (a wide metal bowl shade 38 cm across, white inside, a brass band under its rounded collar, an Edison bulb inside, on a brass rod).

#### Drop

```luau
PlanCeilingLight.Drop: number
```

Units a Pendant's rod hangs from the ceiling to its shade's top (2.5, about 90 cm, by default). It stops 30 cm over the floor.

#### Height

```luau
PlanCeilingLight.Height: number
```

Units its ceiling stands over the floor. 0 (the default) for the plan's own: its room's ceiling's underside, or with none its walls' top.

#### Color

```luau
PlanCeilingLight.Color: Color
```

Its metal: a flush light's bands and base, a pendant's collar, bowl and canopy (near black by default). A pendant's band and rod stay brass.

#### Switch

```luau
PlanCeilingLight.Switch: any
```

When its light is on (`PlanLightSwitch`): DuskToDawn (the default: from when the sun is about 5° over the horizon in the evening until it is again in the morning, as Lighting's sun says), On or Off. Off, it shines nothing and its glass stops glowing.

#### Brightness

```luau
PlanCeilingLight.Brightness: number
```

Its light, times its kind's usual bulb (1, the default): in Lighting's Artistic units its Brightness, in Physical its lumens, 1,600 lm for a flush light, 1,000 lm for a pendant. 0 shines nothing.

#### Temperature

```luau
PlanCeilingLight.Temperature: number
```

Its light's colour temperature in kelvin, and its glass's glow: 2700 (the default) is a warm white household bulb, 4000 a neutral white.

