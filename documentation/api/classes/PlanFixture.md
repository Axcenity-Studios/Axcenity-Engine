---
description: "Inside a FloorPlan: a fixture on the outside of its Wall, Offset along it: an electric meter, a hose tap, a dryer vent, an air conditioner's outdoor unit, or a wall lantern or sconce shining a real light (Kind), each built at its real size, its middle Height over the ground (0: its kind's own)."
---

# PlanFixture

```luau
Instance.new("PlanFixture")
```

Inside a FloorPlan: a fixture on the outside of its Wall, Offset along it: an electric meter, a hose tap, a dryer vent, an air conditioner's outdoor unit, or a wall lantern or sconce shining a real light (Kind), each built at its real size, its middle Height over the ground (0: its kind's own). Its parts are made again on every device whenever the plan changes and are never saved.

It also has every member of [Instance](Instance.md).

### Properties

#### Wall

```luau
PlanFixture.Wall: Instance?
```

The PlanWall it's on, on the outside (on the side away from the room it closes), past the wall's cladding.

#### Kind

```luau
PlanFixture.Kind: any
```

What it is (`PlanFixtureKind`): ElectricMeter (the default: a round glass meter on its grey socket box, with its conduit down into the ground), HoseTap (a brass frost-free tap with a red wheel), DryerVent (a louvred hood with three flaps), AirConditioner (an outdoor unit on a concrete pad 30 cm out from the wall, its pipes running along the ground to the wall and in, with a disconnect box on the wall beside it), WallLantern (a black coach lantern, a bulb shining inside its glass) or WallSconce (an up-and-down cylinder, washing the wall above and below it with two beams).

#### Offset

```luau
PlanFixture.Offset: number
```

Units along its wall from the wall's Start to its middle.

#### Height

```luau
PlanFixture.Height: number
```

Units its middle stands over the ground under it; an AirConditioner's is where its pipes go into the wall. 0 (the default) for its kind's own: a meter 1.5 m up, a tap and a vent 45 cm, an air conditioner's pipes 60 cm, a lantern or sconce 1.75 m. On a level above, over its floor.

#### Color

```luau
PlanFixture.Color: Color
```

Its painted body: a meter's box, a vent's hood, an air conditioner's casing (light grey by default). A tap stays brass.

#### Flip

```luau
PlanFixture.Flip: boolean
```

On the wall's other side (off by default).

#### Switch

```luau
PlanFixture.Switch: any
```

When its light is on (`PlanLightSwitch`): DuskToDawn (the default: from when the sun is about 5° over the horizon in the evening until it is again in the morning, as Lighting's sun says), On or Off. Off, it shines nothing and its glass stops glowing. A lamp's only (WallLantern, WallSconce).

#### Brightness

```luau
PlanFixture.Brightness: number
```

Its light, times its kind's usual bulb (1, the default): in Lighting's Artistic units its Brightness, in Physical its lumens, 450 lm for a lantern, two 400 lm beams for a sconce. 0 shines nothing.

#### Temperature

```luau
PlanFixture.Temperature: number
```

Its light's colour temperature in kelvin, and its glass's glow: 2700 (the default) is a warm white household bulb, 4000 a neutral white.

