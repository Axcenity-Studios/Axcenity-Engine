---
description: "Lua code that runs on the server, from a .server.lua file."
---

# Script

```luau
Instance.new("Script")
```

Lua code that runs on the server, from a `.server.lua` file.

It also has every member of [Instance](Instance.md).

### Properties

#### SourceFile

```luau
Script.SourceFile: string
```

For a script inside an object: the project file its code is in, such as `objects/Door/Open.server.lua`, which every copy shares. Empty for a script in the `scripts` folder. Changing it while the game runs doesn't change the code that runs.

#### Enabled

```luau
Script.Enabled: boolean
```

False stops the script as Destroy would (its handlers disconnected, its waits dropped) after the code running now; true starts it again from the top. A script disabled before the game starts waits until it's enabled. A Script in the `scripts` folder is made again from its file each load, so only a script inside an object keeps Enabled false in the world file.

