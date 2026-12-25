---
description: "Inside a FloorPlan: a fence from Start to End on the plan, round its plot, standing on the ground under it (terrain, or the part it stands on): posts at its ends and evenly between, no more than its Style's bay apart, its rails and its pickets, boards or rails, following the ground or stepping down it (Slope), with a walk or drive Gate if it has one."
---

# PlanFence

```luau
Instance.new("PlanFence")
```

Inside a FloorPlan: a fence from Start to End on the plan, round its plot, standing on the ground under it (terrain, or the part it stands on): posts at its ends and evenly between, no more than its Style's bay apart, its rails and its pickets, boards or rails, following the ground or stepping down it (Slope), with a walk or drive Gate if it has one. Fences that meet share the post there. Its parts are made again on every device whenever the plan changes and are never saved.

It also has every member of [Instance](Instance.md).

### Properties

#### Start

```luau
PlanFence.Start: Vector2
```

One end, on the plan.

#### End

```luau
PlanFence.End: Vector2
```

The other end, on the plan.

#### Style

```luau
PlanFence.Style: any
```

How it's built (`PlanFenceStyle`): Picket (the default: pointed 1x4 pickets 2 1/2 inches apart on two rails, posts with flat caps, posts at most 8 ft apart), Privacy (dog-eared 1x6 boards tight together on three rails, the posts behind them), Ranch (three 1x6 boards on the posts' faces), SplitRail (rough split rails 10 ft long through split posts), Metal (ornamental aluminium: square pickets with spear tops through three rails, posts at most 6 ft apart; black unless its Material is Metal), ChainLink (galvanized 2 inch woven wire diamonds on round pipe posts at most 10 ft apart, under a pipe top rail; galvanized unless its Material is Metal, when its Color is the vinyl coating's), or a garden wall: BrickWall (one brick thick in the Red brick wall finish, piers at most 10 ft apart, a tile creasing and brick on edge coping, stone caps, a stone ball on each gate pier, a boarded gate), StoneWall (18 inches of mortared Fieldstone, cope stones on edge, stone piers at its ends, turns and gates, a five-bar gate) or StuccoWall (rendered block in the Stucco finish, pilasters at most 10 ft apart, a precast cap, an ornamental metal gate). WovenWire is a field fence, as a highway's right of way is fenced: 47 inches of galvanized woven wire under two strands of barbed wire on green studded T-posts at most 12 ft apart, braced wooden posts at its ends, and a galvanized tube farm gate. NoiseWall is a highway's sound wall: 14 ft of ribbed precast concrete panels slid between capped steel H-posts 16 ft apart, each bay level and stepping down slopes; it has no gates, so an opening is left open. A wall is laid in its finish tinted by Color, unless Material or MaterialVariant names another.

#### Height

```luau
PlanFence.Height: number
```

Units from the ground to the top of its pickets, boards or top rail (3.05: 3 1/2 ft). Its posts stand on the ground under them and reach a little into it.

#### Slope

```luau
PlanFence.Slope: any
```

On sloping ground (`PlanFenceSlope`): Follow (the default: racked, its rails parallel to the ground from post to post) or Step (each bay level on the higher ground at its ends, stepping down the slope).

#### Gate

```luau
PlanFence.Gate: any
```

A gate in it (`PlanFenceGate`): None (the default), Walk (one leaf 40 inches wide) or Drive (two leaves, 12 ft across), between heavier gate posts, on strap hinges with a latch.

#### GateAt

```luau
PlanFence.GateAt: number
```

Where the gate's middle is along it: 0 at its Start, 1 at its End (0.5, the middle). A gate keeps clear of its end posts.

#### Material

```luau
PlanFence.Material: EnumMaterial | "Plastic" | "SmoothPlastic" | "Wood" | "WoodPlanks" | "Marble" | "Granite" | "Concrete" | "Slate" | "Brick" | "Fabric" | "Sand" | "Metal" | "Glass" | "Neon" | "Ice" | "Rubber"
```

What it's made of.

#### MaterialVariant

```luau
PlanFence.MaterialVariant: string
```

A material file it's drawn with instead of Material, tinted by Color. Empty for none.

#### Color

```luau
PlanFence.Color: Color
```

The color of its posts, rails and pickets or boards (white paint by default).

