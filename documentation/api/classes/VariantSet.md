---
description: "Design options (engineering toolkit M6), inside DataLayerService: its Variants are the choices, and at most one is active (ActiveVariant)."
---

# VariantSet

```luau
Instance.new("VariantSet")
```

Design options (engineering toolkit M6), inside DataLayerService: its Variants are the choices, and at most one is active (ActiveVariant). Switch with set:Activate(name) or the editor's Layers panel; switching back puts back everything the last one changed.

It also has every member of [Instance](Instance.md).

### Properties

#### ActiveVariant

```luau
VariantSet.ActiveVariant: string
```

The Name of the set's active Variant, "" for none. Read-only for scripts: set:Activate(name) switches it.

### Functions

#### Activate

```luau
VariantSet:Activate(name: string?): ()
```

Scripts only (engineering toolkit M6): makes the Variant named `name` the set's active one, or none for nil. What the one before changed is put back first, then the new one's overrides set their properties and its ShowLayers and HideLayers switch data layers on and off. Every player sees the change. Errors if the set has no such Variant.

```lua
local facade = game:GetService("DataLayerService").Facade
facade:Activate("Option B")
print(facade:GetActive().Name) -- Option B
facade:Activate(nil) -- back to how the house was built
```

#### GetActive

```luau
VariantSet:GetActive(): Variant?
```

The set's active Variant, or nil when none is. Variants stay on the server, so on a player's device this is nil: read the set's ActiveVariant for the name, which every device sees.

