---
description: "A sheet of cloth that physics simulates: a flag, banner, curtain, cape or sheet hung by its top edge from Attachment0 to Attachment1."
---

# Cloth

```luau
Instance.new("Cloth")
```

A sheet of cloth that physics simulates: a flag, banner, curtain, cape or sheet hung by its top edge from Attachment0 to Attachment1. It hangs Height below that edge, drapes over and pushes against what it touches, flaps in the GlobalWind and follows the parts it hangs from as they move (put both Attachments on a character's back for a cape). On a pole that stands up it flies out the way Attachment0 faces. Every device simulates its own. In the editor it's drawn hanging flat, as it starts when Play begins.

It also has every member of [Instance](Instance.md).

### Properties

#### Attachment0

```luau
Cloth.Attachment0: Instance?
```

Where its top edge starts. With Attachment1 it's held along the line between them.

#### Attachment1

```luau
Cloth.Attachment1: Instance?
```

Where its top edge ends. A Cloth needs both Attachments.

#### Enabled

```luau
Cloth.Enabled: boolean
```

When false it isn't simulated or drawn.

#### Height

```luau
Cloth.Height: number
```

How far it hangs below its top edge, in units, from 0.1 to 500. The default is 4.

#### Pinned

```luau
Cloth.Pinned: string
```

How its top edge is held. "Edge" (the default): all along it, like a curtain, banner, flag or cape. "Corners": only at its two top corners, so it's a little wider than the gap and sags between them, like a sheet on two hooks.

#### Color

```luau
Cloth.Color: Color
```

Its colour.

#### Material

```luau
Cloth.Material: EnumMaterial | "Plastic" | "SmoothPlastic" | "Wood" | "WoodPlanks" | "Marble" | "Granite" | "Concrete" | "Slate" | "Brick" | "Fabric" | "Sand" | "Metal" | "Glass" | "Neon" | "Ice" | "Rubber"
```

What it's made of, which sets how it looks (Fabric by default).

#### Transparency

```luau
Cloth.Transparency: number
```

From 0 (solid, the default) to 1 (invisible).

#### Mass

```luau
Cloth.Mass: number
```

How much it weighs in all, in the same mass as parts. The default is 1.

#### Stiffness

```luau
Cloth.Stiffness: number
```

From 0 (stretches like rubber) to 1 (the default: hardly stretches).

#### BendStiffness

```luau
Cloth.BendStiffness: number
```

From 0 (folds like silk) to 1 (stiff canvas that keeps its shape). The default is 0.02.

#### Damping

```luau
Cloth.Damping: number
```

From 0 to 1: how quickly its swinging and flapping die down. The default is 0.1.

#### Resolution

```luau
Cloth.Resolution: number
```

How many points across its top edge it's simulated with, 2 to 48, or 0 (the default) for about two a unit of its width, at most 16. Points down follow from its Height. More is smoother and costs more: 16 across is about 1 ms a step.

#### Thickness

```luau
Cloth.Thickness: number
```

How thick it is where it touches things, in units. The default is 0.05.

#### WindAffected

```luau
Cloth.WindAffected: boolean
```

When true (the default) the Workspace's GlobalWind blows it and makes it flap.

#### CanCollide

```luau
Cloth.CanCollide: boolean
```

When true (the default) it drapes over and pushes against parts and terrain. It never collides with an unanchored part it hangs from.

