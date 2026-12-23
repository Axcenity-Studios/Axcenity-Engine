---
description: "Put it inside a garment (a skinned MeshPart worn on a character, such as a skirt, coat or baggy trousers) to make the garment's loose cloth swing, trail and settle as the character moves, instead of only following the body."
---

# ClothSimulation

```luau
Instance.new("ClothSimulation")
```

Put it inside a garment (a skinned MeshPart worn on a character, such as a skirt, coat or baggy trousers) to make the garment's loose cloth swing, trail and settle as the character moves, instead of only following the body. How far each bit may swing comes from how far it hangs off the body, so what fits stays put and what hangs loose moves. It's pushed out of the body, so it doesn't sink in. Every device simulates its own; it moves only while the game runs.

It also has every member of [Instance](Instance.md).

### Properties

#### Enabled

```luau
ClothSimulation.Enabled: boolean
```

When false the garment is drawn moving with the body only, as it is without a ClothSimulation.

#### Looseness

```luau
ClothSimulation.Looseness: number
```

From 0 to 1: how far the cloth may swing from where it's worn, for each unit it hangs off the body. At 0 nothing swings. The default is 0.5. Parts of the garment that sit on the skin, such as a waistband or cuffs, stay on it whatever this is.

#### Stiffness

```luau
ClothSimulation.Stiffness: number
```

From 0 (stretches like jersey) to 1 (hardly stretches). The default is 0.8.

#### Damping

```luau
ClothSimulation.Damping: number
```

From 0 to 1: how quickly its swinging dies down. The default is 0.15.

#### WindAffected

```luau
ClothSimulation.WindAffected: boolean
```

When true (the default) the Workspace's GlobalWind blows the loose cloth.

