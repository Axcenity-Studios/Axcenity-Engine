---
description: "A walk across the navigation mesh, from PathService:CreatePath()."
---

# Path

A walk across the navigation mesh, from `PathService:CreatePath()`. While a computed path is kept, every rebuild of the mesh checks it again, so `Blocked` fires when something moves across it. A path nothing holds is forgotten with its handlers; `Destroy` forgets one sooner.

### Properties

#### Status

```luau
Path.Status: string
```

`"NotComputed"` before `Compute`, `"Success"` when it found a walk, or `"NoPath"` when it didn't (`Reason` says why).

#### Reason

```luau
Path.Reason: string?
```

Why there's no path: `"StartOffMesh"` (the start isn't on walkable ground), `"DestinationOffMesh"`, or `"NotConnected"` (no walkable route joins them). nil when there's a path.

#### Blocked

```luau
Path.Blocked: Signal
```

Fires when a rebuilt mesh cuts the computed path, with the number of the first waypoint that can't be reached any more (from 1): `function(index) ... end`. Compute again to go round. A mesh is rebuilt about 0.6 s after an anchored part moves.

#### Unblocked

```luau
Path.Unblocked: Signal
```

Fires when a rebuilt mesh opens a blocked path again.

### Functions

#### Compute

```luau
Path:Compute(from: Vector3, to: Vector3): string
```

Finds the walk from `from` to `to` on the mesh as it stands, at once (the first call builds the mesh), and returns `Status`. Each point is moved onto the ground under it.

#### GetWaypoints

```luau
Path:GetWaypoints(): { Vector3 }
```

The corners of the walk, from the start to the destination, both on the ground. A character can walk straight from each to the next. Empty without a path.

#### Destroy

```luau
Path:Destroy(): ()
```

Forgets the path: it stops being checked, its handlers are dropped and `Status` goes back to `"NotComputed"`.

