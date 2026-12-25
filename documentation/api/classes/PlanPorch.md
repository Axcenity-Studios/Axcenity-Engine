---
description: "Inside a FloorPlan: a porch or patio along the outside of a wall from Start to End, reaching Depth out from the wall's face."
---

# PlanPorch

```luau
Instance.new("PlanPorch")
```

Inside a FloorPlan: a porch or patio along the outside of a wall from Start to End, reaching Depth out from the wall's face. Each part can be on or off: a deck at the floor closed in by a skirt down into the ground (or on piers) with steps down from the middle of its front, or a patio laid on the ground (Raised off); a railing; posts at most PostSpacing apart carrying a beam; and a roof (RoofShape shed, flat, gable or hip) from under the main roof's eaves out over the beam with its own gutter and downspouts. Its parts are made again on every device whenever the plan changes and are never saved.

It also has every member of [Instance](Instance.md).

### Properties

#### Start

```luau
PlanPorch.Start: Vector2
```

One end, along the outside of a wall, on the plan. It reaches out from the wall's face on the side away from the house; an end at a corner reaches round to the corner's outside.

#### End

```luau
PlanPorch.End: Vector2
```

Its other end, along the same wall, on the plan.

#### Depth

```luau
PlanPorch.Depth: number
```

How far it reaches out from the wall's face to its posts' outside, in units (6 by default).

#### Deck

```luau
PlanPorch.Deck: boolean
```

A deck at the floor (its top level with the rooms' floors), its boards running out from the wall.

#### DeckMaterial

```luau
PlanPorch.DeckMaterial: EnumMaterial | "Plastic" | "SmoothPlastic" | "Wood" | "WoodPlanks" | "Marble" | "Granite" | "Concrete" | "Slate" | "Brick" | "Fabric" | "Sand" | "Metal" | "Glass" | "Neon" | "Ice" | "Rubber"
```

What the deck and steps are made of (WoodPlanks by default).

#### DeckMaterialVariant

```luau
PlanPorch.DeckMaterialVariant: string
```

A material file the deck is drawn with instead of DeckMaterial. Empty for none.

#### DeckColor

```luau
PlanPorch.DeckColor: Color
```

The deck's and steps' color.

#### Skirt

```luau
PlanPorch.Skirt: boolean
```

Closes in under the deck's three open edges, down into the ground, in the plinth's or foundation's material. Off, the deck stands on a pier under each post.

#### Steps

```luau
PlanPorch.Steps: boolean
```

Steps down from the middle of its front to the ground, each no taller than 0.6, where the deck stands higher than that over the ground there.

#### PostSpacing

```luau
PlanPorch.PostSpacing: number
```

The most units between its posts' middles (8 by default). With steps, the bays are an odd number so the steps meet the middle one.

#### PostWidth

```luau
PlanPorch.PostWidth: number
```

How wide its posts and beam are, in units.

#### PostShape

```luau
PlanPorch.PostShape: any
```

Its posts' shape: Square (the default) or Round, each with a base and a cap.

#### PostMaterial

```luau
PlanPorch.PostMaterial: EnumMaterial | "Plastic" | "SmoothPlastic" | "Wood" | "WoodPlanks" | "Marble" | "Granite" | "Concrete" | "Slate" | "Brick" | "Fabric" | "Sand" | "Metal" | "Glass" | "Neon" | "Ice" | "Rubber"
```

What its posts and beam are made of (painted Wood by default).

#### PostMaterialVariant

```luau
PlanPorch.PostMaterialVariant: string
```

A material file its posts and beam are drawn with instead of PostMaterial. Empty for none.

#### PostColor

```luau
PlanPorch.PostColor: Color
```

Its posts' and beam's color.

#### Roof

```luau
PlanPorch.Roof: boolean
```

A shed roof from under the main roof's eaves out over its beam, in the main roof's material, with flashing up the wall, boards up its sides and the main roof's fascia, gutter and soffit along its eave. Its downspouts come down past the deck's ends; the main roof's downspouts over it stop on it.

#### RoofPitch

```luau
PlanPorch.RoofPitch: number
```

Degrees its roof falls from the wall (14 by default), flatter where that would bring its beam lower than 6.5 over the deck.

#### Raised

```luau
PlanPorch.Raised: boolean
```

With Deck on: the deck stands at the rooms' floor, with its skirt or piers and steps. Off, the floor is a patio laid on the ground (a little above it), with no skirt, piers or steps.

#### Posts

```luau
PlanPorch.Posts: boolean
```

Posts at most PostSpacing apart carrying a beam along its front. Off, it has none, and a roof hangs off the wall like an awning.

#### Railings

```luau
PlanPorch.Railings: boolean
```

A railing round a raised deck's open edges (off by default), open where its steps go down.

#### RoofShape

```luau
PlanPorch.RoofShape: any
```

Its roof's shape when Roof is on: Shed (one slope from the wall, the default), Flat (nearly level), Gable (a ridge out from the wall with a gable over the front) or Hip (sloping on all three open sides).

#### MatchHouseRoof

```luau
PlanPorch.MatchHouseRoof: boolean
```

Its roof is covered in the main roof's covering (on by default). Off, it uses RoofCovering instead.

#### RoofCovering

```luau
PlanPorch.RoofCovering: any
```

Its roof's own covering, when MatchHouseRoof is off (a PlanRoofCovering, Plain by default).

#### RailingStyle

```luau
PlanPorch.RailingStyle: any
```

How its railing is built (`PlanRailingStyle`, Porch by default), as a PlanStair's `RailingStyle`. Its posts, when it has them, stay its own.

