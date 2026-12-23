---
description: "A rope or cord that physics simulates along its length: it sags between Attachment0 and Attachment1 (or hangs from Attachment0 alone), swings, drapes over what it touches, blows in the GlobalWind and holds up the unanchored parts at its ends."
---

# Rope

```luau
Instance.new("Rope")
```

A rope or cord that physics simulates along its length: it sags between Attachment0 and Attachment1 (or hangs from Attachment0 alone), swings, drapes over what it touches, blows in the GlobalWind and holds up the unanchored parts at its ends. Every device simulates its own, so it looks smooth everywhere; what it pulls is the part owner's. In the editor it's drawn hanging still, as it starts when Play begins. Unlike a RopeConstraint, which only stops its parts getting further apart, it has weight and shape.

It also has every member of [Instance](Instance.md).

### Properties

#### Attachment0

```luau
Rope.Attachment0: Instance?
```

The Attachment it hangs from. It must be on a part; with none it isn't simulated or drawn.

#### Attachment1

```luau
Rope.Attachment1: Instance?
```

The Attachment its other end is tied to, or nil to let that end hang free, Length below Attachment0.

#### Enabled

```luau
Rope.Enabled: boolean
```

When false it's left out of the simulation and not drawn (true by default).

#### Length

```luau
Rope.Length: number
```

How long it is, in units (10 by default). Shorter than the gap between its attachments, it's pulled taut and stretches as its Stiffness lets it.

#### Thickness

```luau
Rope.Thickness: number
```

How thick it's drawn and collides, in units (0.2 by default).

#### Color

```luau
Rope.Color: Color
```

Its color (a rope's tan by default), tinting its Material's look.

#### Material

```luau
Rope.Material: EnumMaterial | "Plastic" | "SmoothPlastic" | "Wood" | "WoodPlanks" | "Marble" | "Granite" | "Concrete" | "Slate" | "Brick" | "Fabric" | "Sand" | "Metal" | "Glass" | "Neon" | "Ice" | "Rubber"
```

What it looks like it's made of (`Enum.Material`, Fabric by default), as for a part.

#### Mass

```luau
Rope.Mass: number
```

How much the whole rope weighs, in the same mass as parts (1 by default). Heavier ropes sag the same but pull harder on what they hold and swing slower when struck.

#### Stiffness

```luau
Rope.Stiffness: number
```

How little it stretches, from 0 (a bungee cord) to 1 (the default: it hardly stretches, even holding up a part much heavier than itself).

#### BendStiffness

```luau
Rope.BendStiffness: number
```

How much it keeps its curve, from 0 (a floppy rope that folds anywhere) to 1 (a stiff cable or hose); 0.05 by default.

#### Damping

```luau
Rope.Damping: number
```

How quickly its swinging dies down, from 0 (swings on) to 1 (stops at once); 0.1 by default.

#### Segments

```luau
Rope.Segments: number
```

How many pieces it's simulated in, 1 to 199, or 0 (the default) for about two a unit of Length. More is smoother and costs more.

#### WindAffected

```luau
Rope.WindAffected: boolean
```

When true (the default) the Workspace's GlobalWind blows it about.

#### CanCollide

```luau
Rope.CanCollide: boolean
```

When true (the default) it rests on, drapes over and pushes parts and terrain, and parts land on it. It never collides with the parts its own ends are on.

#### LinkMesh

```luau
Rope.LinkMesh: string
```

A model drawn along the rope instead of the round rope, such as a chain link, a piece of cable or a bead: its file in the project, as a MeshPart's MeshId. Its longest side goes along the rope and it's sized so it's as wide as Thickness. Empty (the default) draws a round rope in its Color and Material. Only the look changes: it's simulated and collides as before.

#### LinkStyle

```luau
Rope.LinkStyle: string
```

How LinkMesh is laid along the rope. "Links" (the default): stiff copies one after another, each turned LinkTwist further round, like a chain. "Bend": the copies bend with the rope, like a cable or a braid.

#### LinkLength

```luau
Rope.LinkLength: number
```

Units from one LinkMesh copy to the next along the rope, or 0 (the default) for the model's own length. Set it shorter than the model for links that hook into each other. The spacing is stretched a little so a whole number of copies fit.

#### LinkTwist

```luau
Rope.LinkTwist: number
```

Degrees each LinkMesh link turns about the rope from the one before, with LinkStyle "Links". 90 (the default) hooks a chain's links into each other; 0 keeps them all the same way up.

