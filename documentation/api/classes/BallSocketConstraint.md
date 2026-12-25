---
description: "Holds two attachments together and lets them turn any way, like a shoulder or a pendulum."
---

# BallSocketConstraint

```luau
Instance.new("BallSocketConstraint")
```

Holds two attachments together and lets them turn any way, like a shoulder or a pendulum. LimitsEnabled keeps Attachment1's axis within UpperAngle of Attachment0's, or SwingLimitsEnabled within an angle each way; TwistLimitsEnabled limits twisting around it, and AngularDamping slows its turning.

It also has every member of [Instance](Instance.md).

### Properties

#### Attachment0

```luau
BallSocketConstraint.Attachment0: Instance?
```

The Attachment on the first part. The joint's axis is this attachment's X axis (its `Axis`).

#### Attachment1

```luau
BallSocketConstraint.Attachment1: Instance?
```

The Attachment on the second part, held to Attachment0.

#### Enabled

```luau
BallSocketConstraint.Enabled: boolean
```

On (the default), it joins the attachments' parts. Off, it holds nothing.

#### Visible

```luau
BallSocketConstraint.Visible: boolean
```

On, the game draws it in Color: a coil for a spring, a line for a rope or rod, an axle or ball for the others. Off by default; the editor's Constraints overlay always shows it.

#### Color

```luau
BallSocketConstraint.Color: Color
```

The color it's drawn in while Visible.

#### BreakForce

```luau
BallSocketConstraint.BreakForce: number
```

How much force (mass times units a second squared: a 1×1×1 plastic block weighs 196.2) holds it together before it breaks, turns off and fires Broken. 0 (the default) never breaks. A weld with a BreakForce or BreakTorque holds its parts as two bodies joined by a joint, so its parts aren't one assembly.

#### BreakTorque

```luau
BallSocketConstraint.BreakTorque: number
```

How much torque holds it together before it breaks, turns off and fires Broken; a weld's is measured halfway between its parts. 0 (the default) never breaks.

#### LimitsEnabled

```luau
BallSocketConstraint.LimitsEnabled: boolean
```

On, Attachment1's axis can only lean UpperAngle from Attachment0's.

#### UpperAngle

```luau
BallSocketConstraint.UpperAngle: number
```

While LimitsEnabled is on, how far Attachment1's axis can lean from Attachment0's, in degrees.

#### TwistLimitsEnabled

```luau
BallSocketConstraint.TwistLimitsEnabled: boolean
```

On, Attachment1 can only twist around its axis between TwistLowerAngle and TwistUpperAngle.

#### TwistLowerAngle

```luau
BallSocketConstraint.TwistLowerAngle: number
```

While TwistLimitsEnabled is on, the farthest it twists one way, in degrees.

#### TwistUpperAngle

```luau
BallSocketConstraint.TwistUpperAngle: number
```

While TwistLimitsEnabled is on, the farthest it twists the other way, in degrees.

#### SwingLimitsEnabled

```luau
BallSocketConstraint.SwingLimitsEnabled: boolean
```

On, Attachment1's axis leans within four angles of its own instead of the UpperAngle cone: SwingUpAngle toward Attachment0's Y axis, SwingDownAngle away from it, SwingRightAngle toward its Z axis and SwingLeftAngle away. For joints that bend further one way than the other, like a hip or a neck.

#### SwingUpAngle

```luau
BallSocketConstraint.SwingUpAngle: number
```

While SwingLimitsEnabled is on, how far Attachment1's axis may lean toward Attachment0's Y axis, in degrees.

#### SwingDownAngle

```luau
BallSocketConstraint.SwingDownAngle: number
```

While SwingLimitsEnabled is on, how far Attachment1's axis may lean away from Attachment0's Y axis, in degrees.

#### SwingLeftAngle

```luau
BallSocketConstraint.SwingLeftAngle: number
```

While SwingLimitsEnabled is on, how far Attachment1's axis may lean away from Attachment0's Z axis, in degrees.

#### SwingRightAngle

```luau
BallSocketConstraint.SwingRightAngle: number
```

While SwingLimitsEnabled is on, how far Attachment1's axis may lean toward Attachment0's Z axis, in degrees.

#### CollideBeyond

```luau
BallSocketConstraint.CollideBeyond: number
```

Above 0, the two parts collide with each other everywhere farther than this many units from the joint, so an upper arm stays out of the chest it hangs from. Near the joint, where such parts usually overlap, they still don't. At 0 they never collide.

#### AngularDamping

```luau
BallSocketConstraint.AngularDamping: number
```

Slows how fast the two parts turn against each other: torque per radian a second. 0 lets them swing freely; a ragdoll's joints use some so its limbs don't flop. It slows leaning only with SwingLimitsEnabled or no limit; with the UpperAngle cone it slows only the twist.

#### AngularStiffness

```luau
BallSocketConstraint.AngularStiffness: number
```

Pulls Attachment1's frame toward TargetOrientation from Attachment0's (lined up, unless that's set): torque per radian it's off. 0 is no pull; a ragdoll's neck and spine use a little, like muscle tone, so a fallen head rests instead of lolling. Like AngularDamping, it acts on leaning only with SwingLimitsEnabled or no limit.

#### TargetOrientation

```luau
BallSocketConstraint.TargetOrientation: Vector3
```

The turn (degrees, YXZ as Orientation) of Attachment1's frame from Attachment0's that AngularStiffness pulls toward: zero is lined up. Each way is read as the limits read it, so with the cone on only its twist counts. A powered Ragdoll sets it every frame to its animated pose.

### Events

#### Broken

```luau
BallSocketConstraint.Broken: Signal
```

Fires once when the force or torque holding it together goes past its BreakForce or BreakTorque. It's already off (Enabled is false). The handler gets no arguments.

