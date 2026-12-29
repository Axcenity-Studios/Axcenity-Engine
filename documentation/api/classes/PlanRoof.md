---
description: "Inside a FloorPlan: a roof over the outside of its walls, whatever their shape, standing on their tops."
---

# PlanRoof

```luau
Instance.new("PlanRoof")
```

Inside a FloorPlan: a roof over the outside of its walls, whatever their shape, standing on their tops. Its slopes rise Pitch degrees from the walls' outer faces and run on past them by Overhang: Hip slopes in from every wall to hips and ridges (the outline's straight skeleton), Gable leaves the short ends standing and walls them up to the ridge, Shed is one slope from the longest wall with the other walls filled up under it, and Flat is one slab. Gambrel, Mansard, Saltbox, DutchGable, ClippedGable and Pyramid are built the same way as Gable and Hip: some slopes bend (LowerPitch, BreakHeight), some ends stand still only part of the way up, and Height sets the peak's height instead of Pitch. Put it in the top level. Its parts are made again on every device whenever the plan changes and are never saved.

It also has every member of [Instance](Instance.md).

### Properties

#### Shape

```luau
PlanRoof.Shape: any
```

Flat (one slab), Shed (one slope rising from the longest wall), Gable (slopes meeting at a ridge, the short ends walled up to it), Hip (every wall sloping in), Gambrel (a barn's gable, its slopes steep below and shallow above), Mansard (a hip roof with steep sides under a shallow top), Saltbox (a gable with its ridge a third of the way back, its long shallow back over the longest wall), DutchGable (a hip roof with a small gable on top at each short end), ClippedGable (a gable whose ends' tops are cut back by small hips) or Pyramid (every wall sloping in to one point over the middle), over any outline (`PlanRoofShape`).

#### Pitch

```luau
PlanRoof.Pitch: number
```

How steeply its slopes rise, in degrees (0 to 75): a gambrel's or mansard's upper slopes. A pyramid's slopes over the walls farthest from its middle; the nearer ones are steeper.

#### Height

```luau
PlanRoof.Height: number
```

How high its peak (or a shed's high side) stands over the walls' tops, in units. 0 (the default) lets Pitch set it; above 0 it sets the slopes' pitch (a gambrel's or mansard's upper slopes) so the peak reaches it.

#### LowerPitch

```luau
PlanRoof.LowerPitch: number
```

How steeply a gambrel's or mansard's lower slopes rise, in degrees. 0 (the default) is the shape's own: 58 for a gambrel, 70 for a mansard.

#### BreakHeight

```luau
PlanRoof.BreakHeight: number
```

In units over the walls' tops: where a gambrel's or mansard's slopes bend, where a Dutch gable's small gables start or where a clipped gable's hips start. 0 (the default) is a share of the roof's height.

#### Parapet

```luau
PlanRoof.Parapet: number
```

How high a flat roof's parapet wall stands over its deck, in units (1.5 by default). The deck sits inside the walls, the parapet rises round it in the walls' outside look under a metal coping, and a scupper at one corner drains into a downspout. 0 lays a slab out over the walls by the Overhang, with a fascia round its edge.

#### Overhang

```luau
PlanRoof.Overhang: number
```

How far its eaves reach out past the walls, in units.

#### Thickness

```luau
PlanRoof.Thickness: number
```

How thick its slopes are, in units.

#### Base

```luau
PlanRoof.Base: number
```

The height it stands on above the plan's ground, in units. 0 is the top of the lowest wall round what it covers, so a wing with lower walls gets a lower roof.

#### Fascia

```luau
PlanRoof.Fascia: boolean
```

If true (the default), a fascia board runs along its eaves over the slopes' cut edge, mitered round the corners (round a flat roof's edge too), and a rake board up each gable's edge, in the plan's TrimColor. Eaves need an Overhang.

#### Gutters

```luau
PlanRoof.Gutters: boolean
```

If true (the default), a half-round gutter hangs on the fascia along a gable or hip roof's eaves, with a downspout down the wall to the ground at each end of a run (by each outside corner of a hip roof). Each downspout reaches the ground under it (the terrain there, over terrain) and a square elbow at its foot turns it out from the wall.

#### SplashBlocks

```luau
PlanRoof.SplashBlocks: boolean
```

If true (the default), a concrete splash block lies on the ground under each downspout's outlet, tilted with the ground.

#### Eaves

```luau
PlanRoof.Eaves: any
```

What's under a gable or hip roof's eaves (`PlanRoofEaves`): Boxed (the default) is a level soffit board from the fascia back to the wall, Open shows a rafter's tail every 2 units, Plain leaves the slope's underside. Eaves need an Overhang.

#### RidgeCaps

```luau
PlanRoof.RidgeCaps: boolean
```

If true (the default), a cap runs along each ridge and hip of a gable or hip roof, in the roof's own material.

#### ValleyFlashing

```luau
PlanRoof.ValleyFlashing: boolean
```

If true (the default), a strip of metal flashing lies down each valley, where two slopes meet in an inside corner.

#### Material

```luau
PlanRoof.Material: EnumMaterial | "Plastic" | "SmoothPlastic" | "Wood" | "WoodPlanks" | "Marble" | "Granite" | "Concrete" | "Slate" | "Brick" | "Fabric" | "Sand" | "Metal" | "Glass" | "Neon" | "Ice" | "Rubber"
```

What it's covered with; walled-up gable ends are the walls' material.

#### MaterialVariant

```luau
PlanRoof.MaterialVariant: string
```

A material file it's drawn with instead of Material, tinted by Color. Empty for none.

#### Color

```luau
PlanRoof.Color: Color
```

Its color.

#### Brackets

```luau
PlanRoof.Brackets: string
```

A model file in the project set along a gable or hip roof's eaves as brackets or corbels, its back on the wall's face and its top under the soffit (or the slope), reaching out to just inside the fascia. The model faces out along its -Z with its back on +Z and Y up, as a PlanOpening's Model does. Empty (the default) for none. Eaves need an Overhang.

#### BracketSpacing

```luau
PlanRoof.BracketSpacing: number
```

The most units between two brackets' middles along an eave (4 by default). There's one near each end of every eave, and the rest are spread evenly between.

#### BracketHeight

```luau
PlanRoof.BracketHeight: number
```

Each bracket's height in units. 0 (the default) keeps the model's own proportions as it's scaled to reach out under the eaves; anything else stretches it to that height.

#### GableAccent

```luau
PlanRoof.GableAccent: string
```

A model file in the project hung at the peak of each gable, in the bargeboards' plane under the rake boards where they meet over the ridge. Its `Accent` object (the arms, under the peak, falling at 45° in the file) is stretched to the roof's Pitch; its `Finial` object (the post above the peak) keeps its proportions. A model without those objects is all accent. It faces out along its -Z with its back on +Z and Y up. Empty (the default) for none.

#### GableAccentWidth

```luau
PlanRoof.GableAccentWidth: number
```

How wide the gable accent is, in units. 0 (the default) makes it 0.3 of its gable's width, from 2 to 8 units.

#### Covering

```luau
PlanRoof.Covering: any
```

What covers its slopes (`PlanRoofCovering`): Plain (the default) is a smooth slab in its Material and MaterialVariant; AsphaltShingles, ClayTiles, ConcreteTiles, Slate, SyntheticSlate, StandingSeam, Corrugated, CedarShakes or Copper lay that roofing over it in courses level with each eave, tinted by Color, with ridge and hip caps of the same material; Gravel ballasts a flat roof.

#### BellyBand

```luau
PlanRoof.BellyBand: boolean
```

If true (the default), a trim board in the plan's TrimColor runs across the foot of each gable end (and a shed roof's filled-up walls), under a small drip cap, covering the joint between the gable's finish and the wall's. Only over a wall with an outside finish or Cladding.

#### Trim

```luau
PlanRoof.Trim: string
```

The materials and colours chosen for its trim, split by semicolons, each `Part: Material r g b` with a material file's path after it where one is drawn ("Trim: Plastic 1 1 1; Gutters: Metal 0.2 0.2 0.2"). `Trim` is the whole roof's (fascia, rakes, soffit, gutters and flashing); `Fascia`, `Rakes`, `Soffit`, `Gutters`, `Flashing` and `RidgeCaps` set a part apart. Empty (the default) keeps the plan's TrimColor paint.

#### GutterLayout

```luau
PlanRoof.GutterLayout: any
```

How its gutters and downspouts are laid out (`PlanRoofGutterLayout`), with Gutters on. Automatic (the default) hangs a gutter only on a run of eaves with a stretch at least 18 units long, so a small roof such as a bay's or a short porch's has none, and gives each gutter a downspout for every 34 units of it, at its ends first (one at the far end of a short run) and round a hip roof at its outside corners spread evenly. AtEveryEnd, what houses saved before this setting keep, hangs a gutter on every eave with a downspout at both ends of each run and at every outside corner of a hip roof. ByHand hangs gutters only by the plan's PlanGutters and downspouts by its PlanDownspouts.

#### Outline

```luau
PlanRoof.Outline: string
```

A roof drawn by hand (the floor plan panel's Draw Roof tool): the outline it covers, as plan points `x z` split by commas ("0 0, 30 0, 30 20, 0 20"), along the walls' middles where it stands on walls; its eaves reach past it by its Overhang. It needn't follow rooms or walls: it can cover part of a house, reach past it or stand on posts, at the height of the lowest wall under its edges (or its own Base). Empty (the default) covers the outside of the plan's walls, or the rooms whose Roof names it. An outline with fewer than three corners, more than 64 or crossing itself is left empty.

#### DownspoutHead

```luau
PlanRoof.DownspoutHead: any
```

What its downspouts have at the top of their run down the wall (`PlanRoofDownspoutHead`): None (the default) runs the pipe straight on from the gutter's outlet, Plain gives each a built-in sheet-metal hopper head, open on top with a band round its rim, the pipe going on down from its foot. A flat roof's parapet scupper always spills into a head, Plain unless one is set. A PlanDownspout's own Head and HeadModel win over it.

#### DownspoutHeadModel

```luau
PlanRoof.DownspoutHeadModel: string
```

A head model for every downspout in place of DownspoutHead (a project or asset library file); "" (the default) for none. Set up as a wall piece: Y up, its front (-Z) facing out of the wall and its back face against it, drawn at its own size, the pipe going into its top and on down from the middle of its bottom.

#### DownspoutStrapModel

```luau
PlanRoof.DownspoutStrapModel: string
```

A model drawn for each strap holding its downspouts to the wall, in place of a plain band; "" (the default) for none. Set up as a wall piece round the pipe (Y up, front -Z, back on +Z against the wall), drawn at its own size.

#### GableEnds

```luau
PlanRoof.GableEnds: string
```

Which edges of a gable, gambrel, saltbox, clipped gable or Dutch gable roof are gable ends, chosen by hand (the Scene view's end switches and ridge ring set it): a plan point `x z` on each end edge, split by commas ("15 0, 15 20" turns a 30 by 20 roof's ridge across). The other edges slope, so a gable roof with one end chosen is hipped at the other, and "none" slopes every edge, a hip roof. An edge is an end only if both its corners stick out and neither neighbour is already one. Empty (the default) puts them on the short ends, worked out.

#### GableVent

```luau
PlanRoof.GableVent: any
```

A louvred attic vent in each of its gable ends (`PlanGableVent`), in the plan's TrimColor, with dark slats behind its frame: None (the default), Triangle (under the peak, its sides at the roof's pitch), Round, HalfRound (its flat side down) or Rectangle. Each is sized to its gable and kept clear of the rake boards and the walls' top; a gable too small for it has none.

#### VentPipes

```luau
PlanRoof.VentPipes: number
```

How many plumbing vent pipes (0, the default, to 4) come up through it: round pipes 8 cm across standing a foot clear of the roof, each in a flashing boot, spread along its back slope (the one facing away from the plan's first door) two thirds of the way up, clear of chimneys and skylights.

