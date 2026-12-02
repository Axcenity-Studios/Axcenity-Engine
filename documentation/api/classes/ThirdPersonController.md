---
description: "Walks, runs, jumps and crouches the character model it is parented to, kinematically, up slopes and steps within its limits, and owns the camera during Play: behind the character, zoomed with the mouse wheel."
---

# ThirdPersonController

```luau
Instance.new("ThirdPersonController")
```

Walks, runs, jumps and crouches the character model it is parented to, kinematically, up slopes and steps within its limits, and owns the camera during Play: behind the character, zoomed with the mouse wheel. Movement is "Walk", "Run", "Crouch" or a custom mode that scripts move. It is not a physics body: tuning its speeds and limits does not change how other parts fall.

It also has every member of [Instance](Instance.md).

### Properties

#### FootPlacement

```luau
ThirdPersonController.FootPlacement: boolean
```

If true, a skinned character plants each foot on what's under it on slopes and stairs, and lowers its hips to match, on each device. It needs an Animator and a skeleton with `LeftFoot` and `RightFoot` bones.

#### Movement

```luau
ThirdPersonController.Movement: string
```

"Walk", "Run" or "Crouch", or any other name for a custom mode: the controller stops moving the character, and scripts and blocks move it. Set "" to clear a custom mode; the controller puts back the built-in mode it had. Set and read from a script or the set-property and property blocks.

#### WalkSpeed

```luau
ThirdPersonController.WalkSpeed: number
```

How fast Movement "Walk" moves, in units a second, on flat ground.

#### RunSpeed

```luau
ThirdPersonController.RunSpeed: number
```

How fast Movement "Run" moves, in units a second, on flat ground.

#### JumpHeight

```luau
ThirdPersonController.JumpHeight: number
```

How high a jump rises, in units. Space jumps during Play.

#### Jump

```luau
ThirdPersonController.Jump: boolean
```

Set true to jump once if the character is on the ground. The controller sets it back to false on its next step, so a jump in the air does nothing.

#### MaxSlopeAngle

```luau
ThirdPersonController.MaxSlopeAngle: number
```

The steepest slope the character walks up, in degrees from flat. A steeper slope stops it.

#### MaxStepHeight

```luau
ThirdPersonController.MaxStepHeight: number
```

The tallest ledge the character steps onto without jumping, in units. A taller one stops it.

#### Crouch

```luau
ThirdPersonController.Crouch: boolean
```

Set true to crouch and false to stand. Holding C crouches too. The character stays crouched while something overhead is in the way of standing.

#### CrouchHeight

```luau
ThirdPersonController.CrouchHeight: number
```

How tall the character is while crouched, in units. Its parts squash toward its feet, and the camera drops as far as its top.

#### CrouchSpeedScale

```luau
ThirdPersonController.CrouchSpeedScale: number
```

0 to 1: how much of WalkSpeed or RunSpeed the character keeps while crouched.

#### SwimDepth

```luau
ThirdPersonController.SwimDepth: number
```

0 to 1: how deep swimmable water must be for the character to swim, as a share of its height above its feet (0.7, its chest). Swimming, it floats with the surface this high up its body.

#### SwimSpeed

```luau
ThirdPersonController.SwimSpeed: number
```

How fast the character swims across, in units a second. The water's WaterCurrent carries it too.

#### SwimVerticalSpeed

```luau
ThirdPersonController.SwimVerticalSpeed: number
```

How fast the character swims up (holding Jump) or down (holding Crouch), in units a second. Jump at the surface leaps out of the water, as from the ground.

#### PushForce

```luau
ThirdPersonController.PushForce: number
```

How hard the character pushes the loose (unanchored) parts it walks into, in force units: each step a part gains PushForce × the step's seconds ÷ its assembly's mass in speed, never more than the character walks into it. 0 (the default) doesn't push, so loose parts stop the character like walls. Around 1500 slides a 1 × 1 × 1 Plastic crate ahead at WalkSpeed; a part far heavier than the push holds still.

#### Sit

```luau
ThirdPersonController.Sit: boolean
```

True while the character sits on a Seat (its Movement reads "Seated"). Set it false to stand the character up a little in front of the seat, as Jump does. Setting it true does nothing; use `seat:Sit(controller)`.

#### MoveDirection

```luau
ThirdPersonController.MoveDirection: Vector3
```

Where the character walks while no move key is held for it, across the ground (Y is ignored); a length under 1 walks that much slower. A controller that doesn't receive input (an NPC's) walks it too. Avatar:Move and MoveTo set it.

#### PlatformStand

```luau
ThirdPersonController.PlatformStand: boolean
```

If true, the controller neither moves nor jumps the character; it stays where it is until this is false again.

#### AutoRotate

```luau
ThirdPersonController.AutoRotate: boolean
```

If true, the character turns about the middle of its body to face the way it walks (a first-person one, the way the camera looks). It's taken to face -Z when Play starts.

#### TurnSpeed

```luau
ThirdPersonController.TurnSpeed: number
```

The fastest the character turns to face the way it walks, in degrees a second (720). Each step turns it part of the way that's left, so it eases into a turn and settles at the end, and a turn started goes on to the end after the keys are let go. 0 turns it at once. A camera at the eyes (a first-person one, or a third-person one zoomed all the way in) turns the character with the camera at once.

#### CameraDistance

```luau
ThirdPersonController.CameraDistance: number
```

How far behind the character the camera sits during Play, in units. The mouse wheel zooms it between CameraMinZoomDistance and CameraMaxZoomDistance and keeps the zoom here.

#### CameraMinZoomDistance

```luau
ThirdPersonController.CameraMinZoomDistance: number
```

The closest the mouse wheel zooms the camera, in units (at least 0.5). At 0.5, zooming all the way in puts the camera at the character's eyes (first person: the eye bones of a skinned body, and the mouse looks round without a button); set it higher to keep the camera behind the character. Set it to CameraMaxZoomDistance to lock the distance.

#### CameraMaxZoomDistance

```luau
ThirdPersonController.CameraMaxZoomDistance: number
```

The farthest the mouse wheel zooms the camera out, in units.

#### CameraHeight

```luau
ThirdPersonController.CameraHeight: number
```

How far above the character's feet the camera looks, in units.

### Events

#### Seated

```luau
ThirdPersonController.Seated: Signal
```

Fires when the character sits down (true and the Seat) or stands up (false and the Seat it left).

#### Landed

```luau
ThirdPersonController.Landed: Signal
```

Fires when the character lands, with how fast it was falling in units a second. A Health in its Model with FallDamage on takes its damage first.

