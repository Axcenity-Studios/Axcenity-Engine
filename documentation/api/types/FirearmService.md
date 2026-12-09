---
description: "Firearm physics for scripts, from game:GetService(\"FirearmService\"): a shot's push (bullet and powder gas momentum), how the gun and hands move after it (slide cycle, muzzle flip, kick), the bullet's flight with drag and real gravity, and layered gunshots that are heard after the sound has travelled and dulled by the air."
---

# FirearmService

Firearm physics for scripts, from `game:GetService("FirearmService")`: a shot's push (bullet and powder gas momentum), how the gun and hands move after it (slide cycle, muzzle flip, kick), the bullet's flight with drag and real gravity, and layered gunshots that are heard after the sound has travelled and dulled by the air. A gun's spec is `{ Cartridge = "9x19mm", Mass = 0.905, Barrel = 0.114, BoreHeight = 0.019, Action = "ShortRecoil", Hands = "TwoHands" }` in SI units (kg, m, N), with optional `SlideMass`, `BarrelMass`, `SpringPreload`, `SpringFull` (N, slide home and fully back), `Travel`, `UnlockTravel`, `Velocity` (m/s, else the cartridge's corrected for the barrel) and `GasSlideShare`; Action is `"Fixed"` (a revolver), `"ShortRecoil"`, `"Blowback"` or `"Gas"`; Hands `"TwoHands"` or `"OneHand"`. Both sides have it.

### Functions

#### GetCartridge

```luau
FirearmService:GetCartridge(name: string): { [string]: any }
```

The load named `name` (`"9x19mm"`, `".45 ACP"`, `".50 AE"`, `"5.7x28mm"`, `".357 Magnum"`, `".38 Special"`, `".380 ACP"`, `".40 S&W"`, `".44 Magnum"`; any case): `{ Name, BulletMass, ChargeMass, Velocity, ReferenceBarrel, Diameter, BallisticCoefficient }` in kg, m/s and m, the coefficient G1 in lb/in². Typical factory figures.

#### GetCartridges

```luau
FirearmService:GetCartridges(): { string }
```

The names of the loads the engine knows.

#### Simulate

```luau
FirearmService:Simulate(spec: { [string]: any }): { [string]: any }
```

What one shot of the gun `spec` describes does: `MuzzleVelocity`, `MuzzleEnergy`, `Supersonic`, `Impulse` (N·s), `FreeRecoilVelocity`, `FreeRecoilEnergy`, `Flip` (the muzzle's highest rise, degrees) and `FlipTime`, `Dip` (below the start after the slide slams home), `Kick` (m back toward the shooter) and `KickTime`, `SettleTime` (back within half a degree), `UnlockTime`, `SlideBackTime`, `SlideHomeTime`, `SlideSpeed`, `PeakForce` (N on the hands) and the muzzle's `SpringFrequency` (Hz) and `SpringDamping`.

#### CreateRecoil

```luau
FirearmService:CreateRecoil(spec: { [string]: any }): Recoil
```

A `Recoil` for the gun `spec` describes: call `Fire` at each shot and `Step` each frame, and add its offsets to the weapon and camera.

#### Cast

```luau
FirearmService:Cast(origin: Vector3, direction: Vector3, load: string | { [string]: any }, params: RaycastParams?): { [string]: any }?
```

Flies a bullet from `origin` toward `direction` (units) with drag and real gravity, ray-casting each 1/240 s of its flight with `workspace:Raycast` and `params`, and returns that hit with `Time` (s since the shot), `Speed` (m/s), `Energy` (J), `Velocity` (units/s) and `Travelled` (m), or nil if it hit nothing in 6 s. `load` is a cartridge's name (its velocity) or a gun's spec (its barrel's).

#### PlayShot

```luau
FirearmService:PlayShot(folder: Instance, position: Vector3, own: boolean?): ()
```

Plays a gunshot at `position` from the Sounds in `folder`, by name: `shot_fp` or `FirstPerson` (the shooter's own, played alone when `own` is true, from `position` so it is heard on the gun), and `shot_near` / `Near`, `shot_mid` / `Mid` and `shot_far` / `Far` for everyone else, blended by how far the camera is (near to 15 m, mid from 40 m to 80 m, far past 160 m). A layer with several Sounds plays one at random, a little faster or slower and louder or softer each time. Each takes its Sound's Volume, PlaybackSpeed, roll-off distances and SoundGroup, and is heard after the time the sound takes to travel from there, dulled by the air on the way.

