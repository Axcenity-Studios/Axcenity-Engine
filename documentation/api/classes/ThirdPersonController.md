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

#### BodyLean

```luau
ThirdPersonController.BodyLean: number
```

0 to 1: how much a skinned character's body leans the way it moves, on each device: into turns, forward as it sets off and back as it pulls up, forward walking uphill and a little back downhill. The head keeps the eyes about level. 0 (the default) doesn't lean. It needs an Animator and a humanoid skeleton with a spine.

#### Movement

```luau
ThirdPersonController.Movement: string
```

"Walk", "Run" or "Crouch", or any other name for a custom mode: the controller stops moving the character, and scripts and blocks move it. Set "" to clear a custom mode; the controller puts back the built-in mode it had. Set and read from a script or the set-property and property blocks.

#### MovementPreset

```luau
ThirdPersonController.MovementPreset: string
```

A named set of movement settings. Setting a new name writes that preset's values into WalkSpeed, RunSpeed, JumpHeight, MaxSlopeAngle, MaxStepHeight, TurnSpeed, PushForce, Acceleration, Deceleration, AirControl, CoyoteTime, JumpBuffer, MaxJumps, JumpCutoff, TerminalVelocity, GroundFriction, CollisionMode, ClimbSpeed, WallClimb, MantleHeight, LedgeGrab, ShimmySpeed, PullUpSpeed, WallJump, SlopeSlide, RunSlide, SlideFriction, HardLandingHeight, LandingRoll, SwimSpeed, SprintSpeed, SprintBuildTime and GravityScale: "Classic" (the default: how characters always moved), "Natural" (moves like a person: a brisk walk, a jog that builds to a sprint, eased starts and stops, a low jump that stays in the air about half a second, ledge climbing and hangs that go along hand over hand and pull up onto the top, a slide when Crouch is pressed at a run, and a hard landing from higher than 6 units, rolled out of at a run; new projects' default character starts on it), "Realistic" (weighty, low jumps, slides on ice and steep slopes, climbs ledges, pushes crates, sweeps for walls), "Arcade" (fast and snappy, high jumps, pushes crates), "Platformer" (double jump, short hops, coyote time, wall jumps, ledge grabs) or "Shooter" (quick starts, low jumps, mantles over cover). Tune any value afterwards: setting the same name again keeps it. "Custom" writes nothing.

#### LookAround

```luau
ThirdPersonController.LookAround: boolean
```

If true, a skinned character looks around while it plays, on each device: into a turn before its body gets there, at people near it and in front of it (picking someone every few seconds, sometimes no one), and, for the player's own character, where the camera looks while that's ahead of it. Its spine, neck and head share the turn, within 75 degrees to the side and 35 up or down, and a FaceControls with GazeMode Animation looks there with its eyes. It needs an Animator and a humanoid skeleton with a head.

#### LookTarget

```luau
ThirdPersonController.LookTarget: Instance?
```

What the character looks at above everything else: a Part, an Attachment, or a Model (its head). It works even with LookAround off; set it to nil to stop. Its head turns to it more quickly than to what it looks at by itself.

#### HandPlacement

```luau
ThirdPersonController.HandPlacement: boolean
```

If true, a skinned character puts its hands on what's beside it, on each device: flat on a wall it's close beside or facing, a little below the shoulder, and resting on a top at waist height (a rail, a counter, a table). Hands ease on and off, slide with the body, and leave things alone while running, in the air or holding a Tool. It needs an Animator, a humanoid skeleton with fingers, and a host that gives foot placement its rays.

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

#### SprintSpeed

```luau
ThirdPersonController.SprintSpeed: number
```

Units a second a run builds up to while Run stays held on the ground, over SprintBuildTime seconds; the sprint holds through a jump and starts again once Run is let go or the character stops. 0, or no more than RunSpeed, never sprints.

#### SprintBuildTime

```luau
ThirdPersonController.SprintBuildTime: number
```

Seconds of holding Run on the ground for a run to build from RunSpeed to SprintSpeed, eased in and out. 0 sprints at once.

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

#### SnowSpeedScale

```luau
ThirdPersonController.SnowSpeedScale: number
```

0 to 1: how much of the Weather's SnowSlowdown the character feels wading through deep snow (1 by default; 0 isn't slowed).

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

#### Acceleration

```luau
ThirdPersonController.Acceleration: number
```

How fast the character speeds up toward the way it's asked to go, in units a second squared. 0 (the default) reaches its speed at once, as characters always have. 100 reaches WalkSpeed 16 in about a sixth of a second.

#### Deceleration

```luau
ThirdPersonController.Deceleration: number
```

How fast the character slows down when nothing asks it to move, in units a second squared. 0 (the default) stops at once. Below Acceleration it slides to a stop.

#### AirControl

```luau
ThirdPersonController.AirControl: number
```

0 to 1: how much steering the character has in the air, as a share of what Acceleration and Deceleration give it on the ground. 1 (the default) steers in the air as on the ground; 0 keeps the speed it left the ground with.

#### CoyoteTime

```luau
ThirdPersonController.CoyoteTime: number
```

Seconds after walking off an edge that a jump still works, as if from the ground. 0 (the default) jumps only from the ground. 0.1 is forgiving without being noticed.

#### JumpBuffer

```luau
ThirdPersonController.JumpBuffer: number
```

Seconds a Jump pressed in the air is kept: landing within that time jumps at once. 0 (the default) keeps none (holding Jump through the landing still jumps again).

#### MaxJumps

```luau
ThirdPersonController.MaxJumps: number
```

How many jumps the character makes before it lands again, the first one included; each in the air needs Jump pressed again. 1 (the default) is one jump; 2 is a double jump.

#### JumpCutoff

```luau
ThirdPersonController.JumpCutoff: number
```

0 to 1: how much of its rising speed a jump loses when Jump is let go before the top, so a tap hops lower than a hold. 0 (the default) always jumps JumpHeight; a script's jump is never cut.

#### TerminalVelocity

```luau
ThirdPersonController.TerminalVelocity: number
```

The fastest the character falls, in units a second. 0 (the default) has no limit.

#### GravityScale

```luau
ThirdPersonController.GravityScale: number
```

How strongly the Workspace's Gravity pulls the character, as a share: 1 (the default) is all of it. JumpHeight stays how high a jump reaches, so below 1 a jump rises and falls more slowly over a longer arc, and falls are slower too. The Natural preset sets 0.25, about 1.75 times real gravity, so a half-metre hop is half a second in the air.

#### GroundFriction

```luau
ThirdPersonController.GroundFriction: number
```

Above 0, speeding up and slowing down (Acceleration and Deceleration) scale with how much the ground under the feet grips, against Plastic's friction, times this: on Ice a character slides. 0 (the default) grips the same everywhere.

#### CollisionMode

```luau
ThirdPersonController.CollisionMode: string
```

How the character finds walls as it walks. "Rays" (the default) casts rays across at a few heights. "Sweep" also sweeps the body's shape (an upright cylinder from just over MaxStepHeight to the head) along each move, so a thin rail, a pillar or an edge between the rays stops it as well; it costs a little more each step.

#### ClimbSpeed

```luau
ThirdPersonController.ClimbSpeed: number
```

Units a second the character climbs at. Walking into a ladder (a part tagged "Ladder", or any part in a Model tagged so) as high as its middle grabs it: pushing toward it climbs up, pulling away climbs down, sideways goes along it, Jump leaps off and Crouch lets go. At the top it climbs over; at the bottom it stands. 0 never climbs. 8 is the default.

#### WallClimb

```luau
ThirdPersonController.WallClimb: boolean
```

On, the character climbs any wall too steep to walk on (steeper than MaxSlopeAngle, not an overhang) as it climbs ladders, at ClimbSpeed. Off (the default), only ladders.

#### MantleHeight

```luau
ThirdPersonController.MantleHeight: number
```

Ledges the character climbs onto: walking or jumping into one whose top is over MaxStepHeight and no higher than this over its feet, with room to stand on it, climbs up onto it at ClimbSpeed and walks on (over a thin wall it carries on off the far side, a vault). Crouch lets go. 0 (the default) never mantles.

#### LedgeGrab

```luau
ThirdPersonController.LedgeGrab: boolean
```

On, a falling character pushed toward a ledge whose top is within its hands' reach hangs from it, its head at the top: pushing toward the wall or Jump pulls up onto it, sideways goes along the ledge to its end, and pushing away or Crouch drops. Off (the default), it falls past.

#### ShimmySpeed

```luau
ThirdPersonController.ShimmySpeed: number
```

Units a second a character hanging from a ledge goes along it (LedgeGrab), its hands going over one another on the top with HandPlacement on. 0 (the default) goes at ClimbSpeed, as it always did; the Natural preset sets 2 (0.7 m/s).

#### PullUpSpeed

```luau
ThirdPersonController.PullUpSpeed: number
```

Units a second a character hanging from a ledge rises as it pulls up onto it (LedgeGrab): the default character's PullUp take keeps step with it however fast, pulling up, pressing over the edge, bringing a knee up and standing, and the pull-up ends with it standing on the top. 0 (the default) rises at ClimbSpeed and steps just over the edge, as it always did; the Natural preset sets 3.5 (about 1.4 s).

#### WallJump

```luau
ThirdPersonController.WallJump: boolean
```

On, Jump pressed in the air beside a wall (upright, too steep to walk on) jumps as from the ground and kicks the character away from the wall at its walking speed; the kick fades over about half a second. A wall jump counts as the first jump, so with MaxJumps 2 a double jump can follow. Off (the default), Jump in the air does what MaxJumps says.

#### SlopeSlide

```luau
ThirdPersonController.SlopeSlide: boolean
```

On, a character standing on ground steeper than MaxSlopeAngle (but not a wall) slides down it: gravity speeds it up along the slope, no faster than it walks (or runs), it steers across the slope but not up it, and it stops sliding where the ground is walkable. Off (the default), it stands still there, as always.

#### RunSlide

```luau
ThirdPersonController.RunSlide: boolean
```

On, Crouch pressed while the character runs on the ground slides it along the ground, low, at the speed it ran: the keys steer it a little, it slows by SlideFriction and ends at a crouched walk's speed, crouched while Crouch is still held. Jump jumps out of it; a wall stops it; off an edge it falls. An Animator with SlideStart, Slide and SlideEnd states plays them. Off (the default), Crouch at a run crouches, as always.

#### SlideFriction

```luau
ThirdPersonController.SlideFriction: number
```

How fast a slide from a run (RunSlide) slows, in units a second each second (14: from a sprint of 17, about a second and 10 units).

#### HardLandingHeight

```luau
ThirdPersonController.HardLandingHeight: number
```

Above 0, a fall from higher than this, in units, lands hard: for about half a second the legs take it, slowing the character to a fifth of its speed and back, and it can't jump for the first 0.2 seconds. An Animator with a LandHard state plays it. 0 (the default) lands from any height as always.

#### LandingRoll

```luau
ThirdPersonController.LandingRoll: boolean
```

On, a hard landing (HardLandingHeight) while the character runs on toward where it was going rolls instead: for 0.7 seconds it goes on low (crouched) at the speed it ran and comes up running. A hit stops it. An Animator with a LandRoll state plays it (else Roll). Off (the default), it lands hard.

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

#### BodyCamera

```luau
ThirdPersonController.BodyCamera: number
```

0 to 1: how much the camera, zoomed all the way in to the eyes, moves as one worn on the body does, a bodycam: it dips with each step and sways with each stride (more the faster the character goes), leans into strafes and turns, trails a fast turn a little, dips on landing (more after a longer fall) and breathes while standing. 0 (the default) holds it still; where the character goes and aims doesn't change. The player's UserGameSettings.CameraMotion (the game menu's Camera motion) scales it. New projects' default character starts at 0.5.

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

