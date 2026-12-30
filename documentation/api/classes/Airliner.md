---
description: "An airliner of our own design (transit planes), a twin jet with one aisle at its real size, 38 m long with a 35.8 m wingspan: parked on its wheels at its Position, its nose along its front (-Z), with boarding stairs at its front door on the left while Stairs is on."
---

# Airliner

```luau
Instance.new("Airliner")
```

An airliner of our own design (transit planes), a twin jet with one aisle at its real size, 38 m long with a 35.8 m wingspan: parked on its wheels at its Position, its nose along its front (-Z), with boarding stairs at its front door on the left while Stairs is on. People walk round it and under its wings but not through it. An Attachment named FrontDoor marks where that door opens, for a stair or a jet bridge to meet. It's parked: it can't be flown yet. Its parts are made again whenever it changes and are never saved.

It also has every member of [Instance](Instance.md).

### Properties

#### Position

```luau
Airliner.Position: Vector3
```

Where it stands, in units: the ground under its middle, where its wheels stand.

#### Orientation

```luau
Airliner.Orientation: Vector3
```

Its turn in degrees: its nose faces its front (-Z), and its doors are on its left.

#### Stairs

```luau
Airliner.Stairs: boolean
```

Whether a set of boarding stairs stands at its front door on the left, its platform level with the door's sill. On by default.

