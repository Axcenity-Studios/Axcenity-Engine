---
description: "A double-ended car ferry of our own design (transit ferries), 62 m long and 15 m across: a car deck for two lanes of cars and trucks between two tall casings, a passenger lounge over it with seats, tables, wheelchair spaces and a lift at each end, and a wheelhouse on top."
---

# Ferry

```luau
Instance.new("Ferry")
```

A double-ended car ferry of our own design (transit ferries), 62 m long and 15 m across: a car deck for two lanes of cars and trucks between two tall casings, a passenger lounge over it with seats, tables, wheelchair spaces and a lift at each end, and a wheelhouse on top. It floats with its waterline on the water under its Position, its keel 2.6 m under, its length along its front (-Z). Put within 30 m of a FerrySlip's berth, it docks there instead, end on to the ramp, that end's ramp let down onto the quay's apron. People and vehicles stand on its car deck, stairs, passenger deck and lounge floor; its walls and railings keep them in (its seats and wheelhouse don't block them). They are made again whenever it or the water under it changes and are never saved.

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

