---
description: "A pedestrian signal standing where it is (traffic control): a 16 inch head with the raised hand in orange and the walking person in white, and a countdown of the seconds left to cross, on its own aluminium post or clamped to a pole, with a push button and its sign."
---

# PedestrianSignal

```luau
Instance.new("PedestrianSignal")
```

A pedestrian signal standing where it is (traffic control): a 16 inch head with the raised hand in orange and the walking person in white, and a countdown of the seconds left to cross, on its own aluminium post or clamped to a pole, with a push button and its sign. It follows its Signal (a TrafficSignal): WALK for WalkTime seconds when that one turns green, then the flashing hand counting down to its yellow, then the steady hand; dark while it flashes. In Manual a script sets Light; in Follow, Light says what it shows. Position is its post's foot; its head faces its front (-Z). Its parts are made again on every device whenever what it looks like changes and are never saved; its lamps change without that.

It also has every member of [Instance](Instance.md).

### Properties

#### Position

```luau
PedestrianSignal.Position: Vector3
```

Its post's foot on the ground, in units, or the middle of the pole it's clamped to (Mount Pole) on the ground.

#### Orientation

```luau
PedestrianSignal.Orientation: Vector3
```

Its turn (degrees, as any part's): its head looks along its front (-Z turned by it), across the street to whoever waits on the far side; its push button faces its +X, the arrow along the crosswalk. Keep it upright.

#### Mount

```luau
PedestrianSignal.Mount: any
```

What holds it (Enum.PedestrianSignalMount): Post (its own 4.5 inch aluminium post, the head on top, its bottom 8 feet up) or Pole (clamped to a pole standing at its Position, such as a TrafficSignal's). Post by default.

#### Signal

```luau
PedestrianSignal.Signal: Instance?
```

The TrafficSignal for traffic going the same way: it shows WALK when that one turns green. With none it shows the raised hand.

#### Countdown

```luau
PedestrianSignal.Countdown: boolean
```

If true (the default), the head counts down the seconds left while the hand flashes, beside the symbols; false puts the hand and the person side by side.

#### Button

```luau
PedestrianSignal.Button: boolean
```

If true (the default), a push button with its sign 42 inches up, with a ProximityPrompt named Prompt in its part (PushButton) for players: listen to its Triggered.

#### ButtonArrow

```luau
PedestrianSignal.ButtonArrow: any
```

The way the push button sign's arrow points along the crosswalk (Enum.RoadSignDirection Right or Left). Right by default.

#### WalkTime

```luau
PedestrianSignal.WalkTime: number
```

Seconds of WALK at the start of the green; then the hand flashes, counting down, until the yellow. 7 by default.

#### Mode

```luau
PedestrianSignal.Mode: any
```

What it does (Enum.PedestrianSignalMode): Follow (as its Signal), Manual (it shows Light, for a script to change) or Dark. Follow by default; it's dark too while its Signal flashes or is dark.

#### Light

```luau
PedestrianSignal.Light: any
```

What it shows (Enum.PedestrianSignalLight): Walk, FlashingDontWalk or DontWalk. In Manual, set it to change what it shows; in Follow, the game keeps it saying what it shows (in the editor it's left as you set it).

#### HousingColor

```luau
PedestrianSignal.HousingColor: Color
```

The colour of its head's housing and hood: black by default.

#### CanCollide

```luau
PedestrianSignal.CanCollide: boolean
```

If true (the default), its post and head are solid; its lamps and push button never are.

