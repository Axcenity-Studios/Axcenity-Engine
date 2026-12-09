---
description: "A gun's recoil as it plays out, from FirearmService:CreateRecoil(spec): the engine's simulation of one shot (the slide's cycle, the hands as damped springs), added up over every shot still moving the gun, so quick shots climb."
---

# Recoil

A gun's recoil as it plays out, from `FirearmService:CreateRecoil(spec)`: the engine's simulation of one shot (the slide's cycle, the hands as damped springs), added up over every shot still moving the gun, so quick shots climb. Read the offsets after `Step` each frame and add them to the weapon (and the camera).

### Properties

#### Pitch

```luau
Recoil.Pitch: number
```

Muzzle up, degrees.

#### Yaw

```luau
Recoil.Yaw: number
```

Muzzle sideways, degrees (a little random each shot).

#### Roll

```luau
Recoil.Roll: number
```

Roll, degrees (a little random each shot).

#### Back

```luau
Recoil.Back: number
```

The gun's travel back toward the shooter, units.

#### Up

```luau
Recoil.Up: number
```

The gun's rise, units.

#### Slide

```luau
Recoil.Slide: number
```

The slide's travel, 0 (home) to 1 (fully back), for the newest shot.

#### CameraPitch

```luau
Recoil.CameraPitch: number
```

How much of the flip the camera takes, degrees.

#### CameraYaw

```luau
Recoil.CameraYaw: number
```

How much of the sideways the camera takes, degrees.

#### Moving

```luau
Recoil.Moving: boolean
```

True while a shot still moves the gun.

#### Flip

```luau
Recoil.Flip: number
```

One shot's highest muzzle rise, degrees.

#### Stats

```luau
Recoil.Stats: { [string]: any }
```

What `FirearmService:Simulate` says of the gun.

### Functions

#### Fire

```luau
Recoil:Fire(scale: number?): ()
```

Starts a shot. `scale` (default 1) scales it, for a weaker load or a braced gun.

#### Step

```luau
Recoil:Step(dt: number): ()
```

Moves every shot on by `dt` seconds.

#### Reset

```luau
Recoil:Reset(): ()
```

Forgets every shot: the gun is still.

