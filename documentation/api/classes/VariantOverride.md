---
description: "Inside a Variant: while the Variant is active, sets Target's Property to this override's Value attribute (any value an attribute can hold; not an Instance)."
---

# VariantOverride

```luau
Instance.new("VariantOverride")
```

Inside a Variant: while the Variant is active, sets Target's Property to this override's Value attribute (any value an attribute can hold; not an Instance). Its Base attribute keeps what the property was, to put back.

It also has every member of [Instance](Instance.md).

### Properties

#### Target

```luau
VariantOverride.Target: Instance?
```

The Instance whose property this override sets.

#### Property

```luau
VariantOverride.Property: string
```

The name of the property it sets, such as "Color" or "Material".

