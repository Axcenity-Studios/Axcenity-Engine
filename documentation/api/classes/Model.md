---
description: "Groups the parts of one thing, such as a car or a house."
---

# Model

```luau
Instance.new("Model")
```

Groups the parts of one thing, such as a car or a house.

It also has every member of [Instance](Instance.md).

### Properties

#### ModelStreamingMode

```luau
Model.ModelStreamingMode: EnumModelStreamingMode | "Default" | "Atomic" | "Persistent"
```

How the Model streams. Default: a Model with no Models inside loads and unloads whole, and one with Models inside streams each piece on its own. Atomic: always whole, with the Models inside. Persistent: always on every device.

#### PivotOffset

```luau
Model.PivotOffset: Transform
```

Where the Model's pivot is, from the middle of the box round its parts, and how it's turned: the point the editor's Move and Rotate tools hold the Model by and turn it about (set with the Pivot tool). At the middle, unturned, at first.

#### Locked

```luau
Model.Locked: boolean
```

If true, the editor's viewport can't select or change it, and the building tools leave it alone. It has no effect in a running game.

### Functions

#### ApplyEffect

```luau
Model:ApplyEffect(effect: Effect, source: Instance?): Effect?
```

Scripts only: puts a copy of the Effect `effect` on this Model and returns it. Applying it again does what its StackPolicy says: by default it adds a stack to the copy already here (up to its MaxStacks) and starts its Duration over. `source` (who or what applied it) becomes the copy's Source. An instant Effect changes at once and returns nil.

#### RemoveEffectsFrom

```luau
Model:RemoveEffectsFrom(source: Instance): number
```

Scripts only: removes the Effects on this Model whose Source is `source`, taking their changes back at once, and returns how many.

#### GetStatBase

```luau
Model:GetStatBase(name: string): number
```

The base of the stat `name` (an attribute, or its Health's or character controller's number property, as Effects find it): while lasting Effects modify it, the value it has without them; otherwise its value. `GetAttribute` reads the current value.

#### SetStatBase

```luau
Model:SetStatBase(name: string, base: number): ()
```

Scripts only: sets the base of the stat `name`. Its current value is worked out again from the lasting Effects on it: (base + Adds) × Multiplies. With none, it's the same as setting the value.

#### GetPivot

```luau
Model:GetPivot(): Transform
```

Where it turns and moves from: a part's own Transform, or for a Model the centre of the box around its parts, unturned.

```lua
local house = world.House
local where = house:GetPivot()
house:PivotTo(where * Transform.new(0, 0, -10)) -- move it 10 units forward
```

#### PivotTo

```luau
Model:PivotTo(target: Transform): ()
```

Moves and turns it so its pivot is at `target`. A Model's parts all move together and keep their places relative to each other.

```lua
local house = world.House
house:PivotTo(Transform.new(0, 0, 50) * Transform.Angles(0, math.rad(90), 0))
```

