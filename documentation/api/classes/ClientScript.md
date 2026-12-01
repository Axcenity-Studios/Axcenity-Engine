---
description: "Lua code that runs on the player's side (input, camera), from a .client.lua file."
---

# ClientScript

```luau
Instance.new("ClientScript")
```

Lua code that runs on the player's side (input, camera), from a `.client.lua` file.

It also has every member of [Instance](Instance.md).

### Properties

#### SourceFile

```luau
ClientScript.SourceFile: string
```

For a script inside an object: the project file its code is in, such as `objects/Door/Open.client.lua`, which every copy shares. Empty for a script in the `scripts` folder. Changing it while the game runs doesn't change the code that runs.

#### Enabled

```luau
ClientScript.Enabled: boolean
```

False stops the script as Destroy would (its handlers disconnected, its waits dropped) after the code running now; true starts it again from the top. A script disabled before the game starts waits until it's enabled. A LocalScript in the `scripts` folder is made again from its file each load, so only a script inside an object keeps Enabled false in the world file.

