---
description: "A position and a rotation together."
---

# Transform

A position and a rotation together. `part.Transform` reads and writes the part's Position and Orientation; a Transform isn't saved.

### Properties

#### Position

```luau
Transform.Position: Vector3
```

Where it is.

#### X

```luau
Transform.X: number
```

The position's X.

#### Y

```luau
Transform.Y: number
```

The position's Y.

#### Z

```luau
Transform.Z: number
```

The position's Z.

#### Rotation

```luau
Transform.Rotation: Transform
```

The same turn at the origin.

#### LookVector

```luau
Transform.LookVector: Vector3
```

The way its front faces (its -Z), one unit long.

```lua
local cannon = world.Cannon
local ball = world.Ball
ball.Position = cannon.Position + cannon.Transform.LookVector * 4
ball.AssemblyLinearVelocity = cannon.Transform.LookVector * 100
```

#### RightVector

```luau
Transform.RightVector: Vector3
```

Its right side (its +X), one unit long.

#### UpVector

```luau
Transform.UpVector: Vector3
```

Its top (its +Y), one unit long.

#### identity

```luau
Transform.identity: Transform
```

At the origin with no turn.

### Functions

#### Inverse

```luau
Transform:Inverse(): Transform
```

The Transform that undoes this one: `cf * cf:Inverse()` is `Transform.identity`.

#### Lerp

```luau
Transform:Lerp(goal: Transform, alpha: number): Transform
```

The Transform `alpha` of the way to `goal`: the position in a straight line, and the rotation the short way round.

#### ToWorldSpace

```luau
Transform:ToWorldSpace(other: Transform): Transform
```

`other`, given relative to this Transform, in world space (`cf * other`).

```lua
local car = world.Car
-- A point 2 units above and 5 behind the car, wherever it faces.
local behind = car.Transform:ToWorldSpace(Transform.new(0, 2, 5))
world.Camera.Transform = behind
```

#### ToObjectSpace

```luau
Transform:ToObjectSpace(other: Transform): Transform
```

`other`, given in world space, relative to this Transform (`cf:Inverse() * other`).

#### PointToWorldSpace

```luau
Transform:PointToWorldSpace(point: Vector3): Vector3
```

A point given relative to this Transform, in world space (`cf * point`).

#### PointToObjectSpace

```luau
Transform:PointToObjectSpace(point: Vector3): Vector3
```

A point given in world space, relative to this Transform.

#### VectorToWorldSpace

```luau
Transform:VectorToWorldSpace(direction: Vector3): Vector3
```

A direction given relative to this Transform, turned into world space (the position doesn't count).

#### VectorToObjectSpace

```luau
Transform:VectorToObjectSpace(direction: Vector3): Vector3
```

A direction given in world space, turned into this Transform's space (the position doesn't count).

#### ToEulerAnglesYXZ

```luau
Transform:ToEulerAnglesYXZ(): (number, number, number)
```

The angles around X, Y and Z in radians that `Transform.fromEulerAnglesYXZ` takes: an `Orientation`, in radians.

#### new

```luau
Transform.new(x: (number | Vector3)?, y: number?, z: number?): Transform
```

A Transform at a position with no turn: `Transform.new()`, `Transform.new(position)` or `Transform.new(x, y, z)`.

```lua
-- A position, then a position looking at a point.
world.Crate.Transform = Transform.new(0, 3, 0)
world.Camera.Transform = Transform.new(Vector3.new(0, 10, 20), Vector3.new(0, 0, 0))
```

#### lookAt

```luau
Transform.lookAt(at: Vector3, target: Vector3, up: Vector3?): Transform
```

A Transform at `at` whose front (LookVector) faces `target`, with its top as close to `up` (left out: straight up) as it can be.

```lua
local turret = world.Turret
turret.Transform = Transform.lookAt(turret.Position, world.Target.Position)
```

#### Angles

```luau
Transform.Angles(rx: number?, ry: number?, rz: number?): Transform
```

A turn by these angles in radians around X, then Y, then Z, such as `Transform.Angles(0, math.rad(90), 0)`.

```lua
local part = world.Spinner
part.Transform = part.Transform * Transform.Angles(0, math.rad(45), 0)
```

#### fromEulerAnglesYXZ

```luau
Transform.fromEulerAnglesYXZ(rx: number?, ry: number?, rz: number?): Transform
```

The turn an `Orientation` stands for, in radians: around Z, then X, then Y.

#### fromAxisAngle

```luau
Transform.fromAxisAngle(axis: Vector3, angle: number): Transform
```

A turn by `angle` radians around `axis`.

