---
description: "The game's frame loop, from game:GetService(\"RunService\")."
---

# RunService

The game's frame loop, from `game:GetService("RunService")`.

### Properties

#### Update

```luau
RunService.Update: Signal
```

Fires once every frame, after physics. The handler gets the frame's length in seconds: `function(deltaTime) ... end`.

```lua
local RunService = game:GetService("RunService")
local spinner = world.Spinner
RunService.Update:Connect(function(dt)
	spinner.Transform = spinner.Transform * Transform.Angles(0, dt, 0)
end)
```

#### BeforePhysics

```luau
RunService.BeforePhysics: Signal
```

Fires once every frame, before physics. The handler gets the game time and the frame's length, in seconds: `function(time, deltaTime) ... end`.

#### BeforeRender

```luau
RunService.BeforeRender: Signal
```

Fires once every frame just before it's drawn, after the functions bound with `BindToRenderStep`. The handler gets the frame's length in seconds. ClientScripts only. ClientScripts only.

```lua
-- In a ClientScript: runs before each frame is drawn.
local RunService = game:GetService("RunService")
RunService.BeforeRender:Connect(function(deltaTime)
	world.Compass.Orientation += Vector3.new(0, 90 * deltaTime, 0)
end)
```

### Functions

#### BindToRenderStep

```luau
RunService:BindToRenderStep(name: string, priority: number, callback: (number) -> ()): ()
```

Runs `callback` with the frame's length every frame just before it's drawn, in `priority` order with the others bound (lowest first; `Enum.RenderPriority.Camera.Value` is 200). Binding a name again replaces it. ClientScripts only. ClientScripts only.

#### UnbindFromRenderStep

```luau
RunService:UnbindFromRenderStep(name: string): ()
```

Stops what was bound as `name`. ClientScripts only. ClientScripts only.

#### IsServer

```luau
RunService:IsServer(): boolean
```

Whether this is a Script, on the server.

```lua
local RunService = game:GetService("RunService")
if RunService:IsServer() then
	print("Running on the server")
else
	print("Running on a player's device")
end
```

#### IsClient

```luau
RunService:IsClient(): boolean
```

Whether this is a ClientScript, on the player's side.

#### IsEditor

```luau
RunService:IsEditor(): boolean
```

Whether the game runs in the editor (Play, or the Console), not the player.

#### IsRunning

```luau
RunService:IsRunning(): boolean
```

Whether the game runs: false only in the editor's Console outside Play.

