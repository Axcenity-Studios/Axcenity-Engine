---
description: "One option of a VariantSet: while it's active, each VariantOverride inside it sets a property, and the data layers it names in ShowLayers and HideLayers are switched on and off."
---

# Variant

```luau
Instance.new("Variant")
```

One option of a VariantSet: while it's active, each VariantOverride inside it sets a property, and the data layers it names in ShowLayers and HideLayers are switched on and off.

It also has every member of [Instance](Instance.md).

### Properties

#### ShowLayers

```luau
Variant.ShowLayers: string
```

Data layers this Variant switches on while it's active, their names split by commas. In the editor it sets each one's ActiveOnStart.

#### HideLayers

```luau
Variant.HideLayers: string
```

Data layers this Variant switches off while it's active, their names split by commas.

