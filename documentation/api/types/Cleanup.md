---
description: "Destroys Instances later without waiting, from game:GetService(\"Cleanup\")."
---

# Cleanup

Destroys Instances later without waiting, from `game:GetService("Cleanup")`.

### Functions

#### AddItem

```luau
Cleanup:AddItem(instance: Instance, seconds: number?): ()
```

Destroys `instance` once `seconds` (left out: 10) have passed. Nothing happens if it's destroyed before then. The script carries on at once.

```lua
local Cleanup = game:GetService("Cleanup")
local spark = Instance.new("Part")
spark.Parent = world
Cleanup:AddItem(spark, 2)
```

