---
description: "A road works device standing where it is (traffic control, MUTCD Part 6): a traffic cone, a tall channelizer cone, a tubular marker, a drum, a Type II, Type III or folding barricade, a solar hazard beacon, a temporary rumble strip, a trailer arrow board or a roll-up sign on its spring stand, at its real size, its white bands and rails retroreflective."
---

# WorkZoneDevice

```luau
Instance.new("WorkZoneDevice")
```

A road works device standing where it is (traffic control, MUTCD Part 6): a traffic cone, a tall channelizer cone, a tubular marker, a drum, a Type II, Type III or folding barricade, a solar hazard beacon, a temporary rumble strip, a trailer arrow board or a roll-up sign on its spring stand, at its real size, its white bands and rails retroreflective. Drums and barricades can carry warning lights, flashing or steady, and an arrow board shows a flashing or sequential arrow, chevrons, a double arrow or caution; their lamps change on every device without making it again, flashing together on the clock the traffic signals share. Position is the ground under its middle; its front faces its -Z. Its parts are made again on every device whenever its settings change and are never saved.

It also has every member of [Instance](Instance.md).

### Properties

#### Position

```luau
WorkZoneDevice.Position: Vector3
```

The ground under its middle, in units.

#### Orientation

```luau
WorkZoneDevice.Orientation: Vector3
```

Its turn (degrees, as any part's): its front, the side traffic sees, looks along its -Z. Keep it upright. A rumble strip runs along its X, across the lane.

#### Device

```luau
WorkZoneDevice.Device: any
```

Which device (Enum.WorkZoneDeviceKind): Cone (28 inches, two white bands), SmallCone (18 inches, plain), ChannelizerCone (42 inches, two white stripes, a handle), TubularMarker (a 42 inch tube on a rubber base), Drum (36 inches on a rubber ring), TypeIIBarricade (two striped rails on a steel A-frame), TypeIIIBarricade (three rails on posts, with a ROAD CLOSED sign), FoldingBarricade (a plastic A-frame), HazardBeacon (a 12 inch amber lamp on a post with a solar panel), RumbleStrip (an 11 foot rubber strip), ArrowBoard (a 96 by 48 inch panel of amber lamps on a trailer, showing ArrowMode) or RollUpSign (a 48 inch fabric sign, its face Sign, on a spring stand). Cone by default.

#### WarningLight

```luau
WorkZoneDevice.WarningLight: any
```

Warning lights on a drum or barricade (Enum.WorkZoneLight): None, Flashing (about once a second, every one together) or Steady. A HazardBeacon always has its lamp: it flashes unless this is Steady. None by default.

#### PassSide

```luau
WorkZoneDevice.PassSide: any
```

The side traffic passes it on, seen from its front (Enum.RoadSignDirection Right or Left): a barricade's orange stripes slope down toward it. Right by default.

#### RoadClosed

```luau
WorkZoneDevice.RoadClosed: boolean
```

If true (the default), a TypeIIIBarricade carries the ROAD CLOSED sign (R11-2) on its rails.

#### ArrowMode

```luau
WorkZoneDevice.ArrowMode: any
```

What an ArrowBoard shows, its arrows pointing toward PassSide (Enum.WorkZoneArrowMode): FlashingArrow, SequentialArrow (its shaft lit a third at a time, then its head), SequentialChevron (three chevrons one after another), DoubleArrow (traffic passes either side) or Caution (the four corner lamps). Each shows 37.5 times a minute, every board together. FlashingArrow by default.

#### Sign

```luau
WorkZoneDevice.Sign: any
```

A RollUpSign's face (Enum.RoadSignKind), in its usual words, its arrow or figure toward PassSide. RoadWorkAhead by default.

#### Reflectivity

```luau
WorkZoneDevice.Reflectivity: number
```

How brightly its white bands, rails and sign shine back at headlights, 0 to 1. 1 by default.

#### CanCollide

```luau
WorkZoneDevice.CanCollide: boolean
```

If true (the default), it's solid; its lamps never are.

