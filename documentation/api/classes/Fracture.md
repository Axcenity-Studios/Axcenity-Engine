---
description: "Breaks the Part or MeshPart it's in into pieces."
---

# Fracture

```luau
Instance.new("Fracture")
```

Breaks the Part or MeshPart it's in into pieces. Generate (in its Properties) cuts the part into Pieces convex pieces by Seed and Pattern and saves them as `<name>.fracture.glb`, with which pieces touch in `<name>.fracture.json`. During Play, something hitting the part faster than Threshold, or `Shatter`, replaces the part with its pieces, which fly from the point and fade out after DebrisLifetime. In Progressive DamageMode it breaks a little at a time instead: hits damage the pieces near them, and only what breaks off or loses its support falls.

It also has every member of [Instance](Instance.md).

### Properties

#### Pieces

```luau
Fracture.Pieces: number
```

How many pieces Generate (in its Properties) cuts the part into.

#### Seed

```luau
Fracture.Seed: number
```

The same Seed always makes the same pieces; change it for a different break.

#### Pattern

```luau
Fracture.Pattern: EnumFracturePattern | "Uniform" | "Impact"
```

`Enum.FracturePattern.Uniform` makes pieces of about one size; `Impact` makes more, smaller pieces toward the part's middle, as where something struck it.

#### InteriorMaterial

```luau
Fracture.InteriorMaterial: EnumMaterial | "Plastic" | "SmoothPlastic" | "Wood" | "WoodPlanks" | "Marble" | "Granite" | "Concrete" | "Slate" | "Brick" | "Fabric" | "Sand" | "Metal" | "Glass" | "Neon" | "Ice" | "Rubber"
```

What the faces the cuts make inside the part look like, in the part's color.

#### Threshold

```luau
Fracture.Threshold: number
```

How fast, in units a second, something must hit the part (the two closing at the point they touch) to shatter it. 0 or less: only `Shatter` breaks it.

#### DebrisLifetime

```luau
Fracture.DebrisLifetime: number
```

Seconds the pieces last once the part shatters. They fade out over the last second and are destroyed. 0 keeps them.

#### PiecesId

```luau
Fracture.PiecesId: string
```

The pieces' file, which Generate writes: `<name>.fracture.glb` next to the MeshPart's model, or in `assets/models` for a Part. Empty until it's generated; the part can't shatter until then.

#### DamageMode

```luau
Fracture.DamageMode: EnumFractureDamageMode | "Shatter" | "Progressive"
```

`Enum.FractureDamageMode.Shatter`: one hit past Threshold (or `Shatter`) breaks the whole part. `Progressive`: hits past Threshold, and `Damage`, damage the pieces near them; a piece breaks off past Strength, and two pieces part where their damage together passes ConnectionStrength times the face they share. A part that's anchored stands on the pieces resting on something (Generate finds them); what no longer reaches one falls as one welded piece. Needs the `.fracture.json` Generate writes beside the pieces.

#### Strength

```luau
Fracture.Strength: number
```

In Progressive DamageMode, the damage a piece takes before it breaks off. A hit's damage is its force: its speed times the mass it brings (the reduced mass of the two), for a piece right where it hits, less farther away.

#### ConnectionStrength

```luau
Fracture.ConnectionStrength: number
```

In Progressive DamageMode, the damage two neighbouring pieces take between them, per unit of the face they share, before they part. Lower it for cracks that run, raise it for a wall that only loses pieces.

#### MaxReleasesPerStep

```luau
Fracture.MaxReleasesPerStep: number
```

In Progressive DamageMode, the most anchored pieces let go in one physics step (60 a second); the rest stay up a step or more longer. The first group in a step goes however big it is.

#### MaxActivePieces

```luau
Fracture.MaxActivePieces: number
```

In Progressive DamageMode, the most pieces broken off that may be about at once; past it the oldest go early. 0: no limit.

#### LoadStrength

```luau
Fracture.LoadStrength: number
```

How much load each unit of the faces between its pieces carries before they part: what rests on it, the wheels of cars and characters on it, and its own weight across a span. The load flows to the supports, so a plank snaps under a heavy crate, a bridge under a truck, and what is left above a hole in a wall falls. Faces pressed together hold ten times as much as ones pulled or bent. A Shatter part shatters where it gives; a Progressive one breaks there and drops only what no longer holds. 0: weight never breaks it. Needs the `.fracture.json` Generate writes.

#### Variation

```luau
Fracture.Variation: number
```

0 to 1: how much each connection's strength (for ConnectionStrength and LoadStrength) varies at random, from Seed, so the part never breaks the same tidy way. Attachments in the Fracture are weak spots: connections near one hold as little as a fifth of their strength, and Generate cuts more, smaller pieces there.

### Events

#### Shattered

```luau
Fracture.Shattered: Signal
```

Fires once when the part is replaced by its pieces, hit hard enough or by `Shatter` (in Progressive DamageMode, when it first breaks). The handler gets no arguments; the part has left the game (its Parent is nil) and the pieces are in a Model named after it.

### Functions

#### Shatter

```luau
Fracture:Shatter(point: Vector3?, force: number?): ()
```

Replaces the part with its pieces before the next physics step, flying away from `point` (the part's middle if nil) at up to `force` ÷ the part's mass units a second: that much for the nearest pieces, half for the farthest. Fires Shattered. In Progressive DamageMode it lets every piece go, the ones still standing included. Does nothing until Generate has made the pieces.

#### Damage

```luau
Fracture:Damage(point: Vector3, amount: number): ()
```

A Progressive Fracture (DamageMode) takes a hit at `point` with `amount` as its force before the next physics step, as an impact would: the pieces near it take damage, falling off to none about two pieces' size away, and break off past Strength or part where their damage passes ConnectionStrength times the face they share. What no longer reaches a support falls as one welded piece. Fires Shattered when the part first breaks. Does nothing to a Fracture in Shatter mode, or until Generate has made the pieces.

