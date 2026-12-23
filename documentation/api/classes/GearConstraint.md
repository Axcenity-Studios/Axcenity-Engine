---
description: "Couples two joints so Joint1 moves Ratio times as far as Joint0: two gears on hinges (Ratio 2 turns the second twice for every turn of the first), a belt or chain (Direction Same), or a rack and pinion (a hinge and a PrismaticConstraint: Ratio is how many units the rack slides for each turn)."
---

# GearConstraint

```luau
Instance.new("GearConstraint")
```

Couples two joints so Joint1 moves Ratio times as far as Joint0: two gears on hinges (Ratio 2 turns the second twice for every turn of the first), a belt or chain (Direction Same), or a rack and pinion (a hinge and a PrismaticConstraint: Ratio is how many units the rack slides for each turn). It pushes both ways, so a motor on either joint drives the other, and holding one holds the other. Put it anywhere; it acts while both joints are Enabled and simulated.

It also has every member of [Instance](Instance.md).

### Properties

#### Joint0

```luau
GearConstraint.Joint0: Instance?
```

The joint that leads: a HingeConstraint, CylindricalConstraint or PrismaticConstraint.

#### Joint1

```luau
GearConstraint.Joint1: Instance?
```

The joint that follows Joint0, moving Ratio times as far. Either can drive the other.

#### Ratio

```luau
GearConstraint.Ratio: number
```

How far Joint1 moves for each of Joint0's: turns for each turn between two turning joints (the first gear's teeth over the second's), units for each turn between a turning joint and a sliding one (a rack and pinion), or units for each unit between two slides.

#### Direction

```luau
GearConstraint.Direction: EnumGearDirection | "Opposite" | "Same"
```

`Enum.GearDirection.Opposite` (like two gears that mesh: one turns left, the other right) or `Same` (like a belt or chain). If it runs the wrong way, swap it.

#### Enabled

```luau
GearConstraint.Enabled: boolean
```

Off, the joints move on their own again.

