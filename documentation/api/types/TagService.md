---
description: "Tags on Instances, from game:GetService(\"TagService\")."
---

# TagService

Tags on Instances, from `game:GetService("TagService")`. An Instance counts as tagged while it is in the game. Tags are saved with the world, in prefabs and in save slots, and copied by `Clone`; the editor's Tags panel lists them.

### Functions

#### AddTag

```luau
TagService:AddTag(instance: Instance, tag: string): ()
```

Gives `instance` the tag `tag`. Adding a tag it has does nothing.

```lua
local TagService = game:GetService("TagService")
TagService:AddTag(world.Spikes, "Hazard")
for _, hazard in TagService:GetTagged("Hazard") do
	hazard.Color = Color.fromRGB(255, 0, 0)
end
```

#### RemoveTag

```luau
TagService:RemoveTag(instance: Instance, tag: string): ()
```

Takes the tag `tag` off `instance`.

#### HasTag

```luau
TagService:HasTag(instance: Instance, tag: string): boolean
```

Whether `instance` has the tag `tag`.

#### HasTagUnder

```luau
TagService:HasTagUnder(instance: Instance, prefix: string): boolean
```

Whether `instance` has the tag `prefix` or one under it: a dot makes the hierarchy, so `"Status"` matches `Status.Stunned` (not `StatusBar`).

#### GetTags

```luau
TagService:GetTags(instance: Instance): {string}
```

The tags of `instance`, in the order they were added.

#### GetTagged

```luau
TagService:GetTagged(tag: string): {Instance}
```

Every Instance in the game with the tag `tag`, parents before their children.

```lua
local TagService = game:GetService("TagService")
for _, lamp in TagService:GetTagged("Lamp") do
	lamp.Material = Enum.Material.Neon
end
```

#### GetTaggedUnder

```luau
TagService:GetTaggedUnder(prefix: string): {Instance}
```

Every Instance in the game with the tag `prefix` or one under it (`"Status"` finds `Status.Stunned` and `Status.Frozen`), parents before their children.

#### GetAllTags

```luau
TagService:GetAllTags(): {string}
```

Every tag an Instance in the game has, sorted.

#### GetInstanceAddedSignal

```luau
TagService:GetInstanceAddedSignal(tag: string): Signal
```

An event that fires with an Instance when it gets the tag `tag` while in the game, or joins the game with it (such as a tagged clone put in the World).

```lua
local TagService = game:GetService("TagService")
TagService:GetInstanceAddedSignal("Coin"):Connect(function(coin)
	coin.Transparency = 0
end)
```

#### GetInstanceRemovedSignal

```luau
TagService:GetInstanceRemovedSignal(tag: string): Signal
```

An event that fires with an Instance when it loses the tag `tag`, or leaves the game with it (taken out, or destroyed).

