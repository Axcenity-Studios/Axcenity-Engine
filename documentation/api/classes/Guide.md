---
description: "A guide to draw and place against: an endless line through Point along Direction, or a guide point at Point when Direction is zero."
---

# Guide

```luau
Instance.new("Guide")
```

A guide to draw and place against: an endless line through Point along Direction, or a guide point at Point when Direction is zero. The editor's Guide and Angle Guide tools make them, in a Guides folder in the Workspace; the sketch drawing tools snap to them. Saved with the world, shown only while editing, never in a game.

It also has every member of [Instance](Instance.md).

### Properties

#### Point

```luau
Guide.Point: Vector3
```

A point the guide line goes through, or the guide point itself, in the world.

#### Direction

```luau
Guide.Direction: Vector3
```

Which way the guide line runs, any length; zero makes it a guide point.

