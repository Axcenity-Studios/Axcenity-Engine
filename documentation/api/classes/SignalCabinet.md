---
description: "A traffic signal controller cabinet standing where it is (traffic control): a mill-finish aluminium (or painted) box with a full-height door on a continuous hinge, a three-point latch handle and its lock, the small police door, filtered louvres at the door's foot and a roof that overhangs to shed rain, on a concrete pad or strapped to a pole, with a battery backup cabinet or the power meter beside it if you like."
---

# SignalCabinet

```luau
Instance.new("SignalCabinet")
```

A traffic signal controller cabinet standing where it is (traffic control): a mill-finish aluminium (or painted) box with a full-height door on a continuous hinge, a three-point latch handle and its lock, the small police door, filtered louvres at the door's foot and a roof that overhangs to shed rain, on a concrete pad or strapped to a pole, with a battery backup cabinet or the power meter beside it if you like. Position is the ground under its middle; its door faces its front (-Z). Its parts are made again on every device whenever its settings change and are never saved.

It also has every member of [Instance](Instance.md).

### Properties

#### Position

```luau
SignalCabinet.Position: Vector3
```

The ground under its middle, in units, or under the middle of the pole it's strapped to (Kind PoleMounted).

#### Orientation

```luau
SignalCabinet.Orientation: Vector3
```

Its turn (degrees, as any part's): its door looks along its front (-Z turned by it). Keep it upright.

#### Kind

```luau
SignalCabinet.Kind: any
```

Which cabinet (Enum.SignalCabinetKind): BaseMounted (44 by 56 by 26 inches on a concrete pad), Tall (24 by 66 by 30, on a pad) or PoleMounted (24 by 40 by 16, 30 inches up on two band clamps round a 12 inch pole behind it). BaseMounted by default.

#### BatteryBackup

```luau
SignalCabinet.BatteryBackup: boolean
```

If true, the battery backup cabinet that keeps the signals running in a power cut stands on its left (its +X). False by default.

#### ServiceMeter

```luau
SignalCabinet.ServiceMeter: boolean
```

If true, the power company's meter pedestal stands on its own pad on its right (its -X). False by default.

#### Painted

```luau
SignalCabinet.Painted: boolean
```

If true, it's painted in PaintColor; false (the default) leaves it bare aluminium.

#### PaintColor

```luau
SignalCabinet.PaintColor: Color
```

Its paint when Painted: a dark green by default.

#### CanCollide

```luau
SignalCabinet.CanCollide: boolean
```

If true (the default), it and its pad are solid.

