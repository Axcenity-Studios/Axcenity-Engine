---
description: "A double-ended car ferry of our own design (transit ferries), 62 m long and 15 m across: a car deck for two lanes of cars and trucks between two tall casings, a passenger lounge over it with seats, tables, wheelchair spaces and a lift at each end, and a wheelhouse on top."
---

# Ferry

```luau
Instance.new("Ferry")
```

A double-ended car ferry of our own design (transit ferries), 62 m long and 15 m across: a car deck for two lanes of cars and trucks between two tall casings, a passenger lounge over it with seats, tables, wheelchair spaces and a lift at each end, and a wheelhouse on top. It floats with its waterline on the water under its Position, its keel 2.6 m under, its length along its front (-Z). Put within 30 m of a FerrySlip's berth, it docks there instead, end on to the ramp, that end's ramp let down onto the quay's apron. With a Destination, in a game it sails between the two slips on a timetable (Speed, StopTime), carrying what stands on it; its ramps are then parts of their own (FerryRamp1, FerryRamp2) that come down at each slip. People and vehicles stand on its car deck, stairs, passenger deck and lounge floor; its walls and railings keep them in (its seats and wheelhouse don't block them). They are made again whenever it or the water under it changes and are never saved.

It also has every member of [Instance](Instance.md).

### Properties

#### Position

```luau
Ferry.Position: Vector3
```

Where it floats, in units: its middle, its waterline on the water under here (within 40 units below), or level with here when there's no water.

#### Orientation

```luau
Ferry.Orientation: Vector3
```

Its turn in degrees: its length runs along its front (-Z), so turned as a FerrySlip is, it lies end on to the slip's ramp.

#### Destination

```luau
Ferry.Destination: Instance?
```

The FerrySlip it sails to in a game, and back from, for good: from the slip it lies at (or from where it was put), out along that slip's ramp and in along this one's, its other end first, never turning round. Nil (the default) stands where it is. People and loose parts on it, such as a parked car, go with it.

#### Speed

```luau
Ferry.Speed: number
```

Its top speed in km/h; it speeds up and slows down gently. 22 by default (about 12 knots).

#### StopTime

```luau
Ferry.StopTime: number
```

Seconds it stands at each slip, at least 17: its ramp there comes down over the first 8 and goes up over the last 8. 60 by default.

#### StartDelay

```luau
Ferry.StartDelay: number
```

Seconds it stands at its first slip, its ramp down, before it first sets off. 0 by default.

#### Departed

```luau
Ferry.Departed: number
```

When it set off, in seconds of the clock every device shares (the seconds since 1970): set by the game as it starts, so every device puts it in the same place. 0 while editing. Set it to 0 in a game to send it off again from its first slip.

