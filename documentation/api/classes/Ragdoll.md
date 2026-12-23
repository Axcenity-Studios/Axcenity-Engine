---
description: "A ragdoll for the skinned MeshPart it's in: a capsule Part per main bone, named after the bone, and a BallSocketConstraint per joint, which Build (in its Properties) makes from the skeleton with a humanoid preset's limits."
---

# Ragdoll

```luau
Instance.new("Ragdoll")
```

A ragdoll for the skinned MeshPart it's in: a capsule Part per main bone, named after the bone, and a BallSocketConstraint per joint, which Build (in its Properties) makes from the skeleton with a humanoid preset's limits. While Enabled, physics moves the capsules and they pose the bones; otherwise they follow the animation and physics leaves them out.

It also has every member of [Instance](Instance.md).

### Properties

#### Enabled

```luau
Ragdoll.Enabled: boolean
```

If true, physics moves the ragdoll's capsules and they pose the bones (the MeshPart follows the hips across the ground). Setting it false blends back to the Animator's pose over BlendTime, after playing GetUpState.

#### BlendTime

```luau
Ragdoll.BlendTime: number
```

Seconds to blend from where the ragdoll lies back to the Animator's pose once Enabled is false.

#### GetUpState

```luau
Ragdoll.GetUpState: string
```

The name of the Animator's state to play (with no blend of its own) when Enabled turns false, such as a getting-up clip, or empty to carry on with the state playing.

#### GetUpFaceDownState

```luau
Ragdoll.GetUpFaceDownState: string
```

The state to play instead of GetUpState when the ragdoll lies face down as Enabled turns false (a getting-up clip that starts on the front), or empty to use GetUpState either way.

#### HitReaction

```luau
Ragdoll.HitReaction: number
```

How strongly the character flinches from a Hit while the ragdoll is off: 1 as a body of its weight would, 0 not at all, 2 twice as far.

#### Strength

```luau
Ragdoll.Strength: number
```

While Enabled, how hard its joints pull toward the pose the Animator is playing under it (a powered ragdoll): 0 limp, 1 holding the pose against gravity, as stiff as the heavier side of each joint needs. Set it high as a character is hit and back to 0 as it gives way, so it falls stiffly, then slumps.

### Functions

#### ApplyImpulse

```luau
Ragdoll:ApplyImpulse(bone: string, impulse: Vector3): ()
```

Pushes the body of the bone named `bone` (`"Head"` finds `rig:Head`) through its center of mass: its velocity changes by `impulse` over its mass. Turn the ragdoll on in the same frame (or before) for the push to knock it.

#### Hit

```luau
Ragdoll:Hit(bone: string, impulse: Vector3, point: Vector3?): ()
```

A blow of `impulse` (mass times velocity) to the body of the bone named `bone`, landing at `point` in the world (or the body's middle when nil). While the ragdoll is off, the character flinches away from it as a body of its weight would, joint by joint from that body up to the waist, and springs back to its animation in about half a second (scaled by HitReaction; a flinch never turns a joint more than about 35°). While it's on, it's a push at that point, like ApplyImpulseAtPosition. To knock the character down, turn the ragdoll on and hit it.

