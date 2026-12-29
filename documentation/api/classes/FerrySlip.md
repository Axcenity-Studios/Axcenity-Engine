---
description: "A ferry slip on a quay (transit ferries): a 22 m steel ramp hinged at its Position on the quay's top, reaching out along its front (-Z), its tip hung between two lifting towers level with a ferry's car deck on the water there (never steeper than 1 in 8), with a hinged apron, a walkway, timber wingwalls with fenders, dolphins, bollards and a paved approach."
---

# FerrySlip

```luau
Instance.new("FerrySlip")
```

A ferry slip on a quay (transit ferries): a 22 m steel ramp hinged at its Position on the quay's top, reaching out along its front (-Z), its tip hung between two lifting towers level with a ferry's car deck on the water there (never steeper than 1 in 8), with a hinged apron, a walkway, timber wingwalls with fenders, dolphins, bollards and a paved approach. With no water under its ramp, the quay stands 1.4 m over the water. People and vehicles go down its approach, ramp and apron onto a Ferry docked at it. They are made again whenever it or the water changes and are never saved.

It also has every member of [Instance](Instance.md).

### Properties

#### Position

```luau
FerrySlip.Position: Vector3
```

The middle of its ramp's hinge on the quay's top, in units.

#### Orientation

```luau
FerrySlip.Orientation: Vector3
```

Its turn in degrees: its ramp reaches out along its front (-Z), over the water; its approach runs back behind it.

