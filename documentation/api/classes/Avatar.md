---
description: "One front for a character, in its Model."
---

# Avatar

```luau
Instance.new("Avatar")
```

One front for a character, in its Model. It finds the Model's character controller, Health, Inventory and Animator, making each one that's missing during Play, and its WalkSpeed, RunSpeed, JumpHeight, Sit, PlatformStand, AutoRotate and MoveDirection are the controller's, and Health, MaxHealth, DisplayName and HealthDisplayDistance the Health's: there's one value, so the pieces work the same with or without it. It stores only BreakJointsOnDeath and RagdollOnDeath. Its Animator plays its Idle, Walk, Run, Jump and Fall states, if it has them.

It also has every member of [Instance](Instance.md).

### Properties

#### BreakJointsOnDeath

```luau
Avatar.BreakJointsOnDeath: boolean
```

If true, dying turns off the WeldConstraints and joints in the character (not its Ragdolls') and unanchors its parts, so they fall apart.

#### RagdollOnDeath

```luau
Avatar.RagdollOnDeath: boolean
```

If true, dying turns on every Ragdoll in the character.

#### WalkSpeed

```luau
Avatar.WalkSpeed: number
```

Its controller's WalkSpeed.

```lua
world.SpeedPad.Touched:Connect(function(hit)
	local humanoid = hit.Parent:FindFirstChildOfClass("Avatar")
	if humanoid then
		humanoid.WalkSpeed = 32
	end
end)
```

#### RunSpeed

```luau
Avatar.RunSpeed: number
```

Its controller's RunSpeed.

#### JumpHeight

```luau
Avatar.JumpHeight: number
```

Its controller's JumpHeight.

#### Sit

```luau
Avatar.Sit: boolean
```

Its controller's Sit.

#### PlatformStand

```luau
Avatar.PlatformStand: boolean
```

Its controller's PlatformStand.

#### AutoRotate

```luau
Avatar.AutoRotate: boolean
```

Its controller's AutoRotate.

#### MoveDirection

```luau
Avatar.MoveDirection: Vector3
```

Its controller's MoveDirection.

#### Health

```luau
Avatar.Health: number
```

Its Health's Health; setting it fires HealthChanged (and Died at 0).

```lua
local humanoid = world.Hero.Avatar
humanoid:GetPropertyChangedSignal("Health"):Connect(function()
	print("Health is now", humanoid.Health, "of", humanoid.MaxHealth)
end)
```

#### MaxHealth

```luau
Avatar.MaxHealth: number
```

Its Health's MaxHealth.

#### DisplayName

```luau
Avatar.DisplayName: string
```

Its Health's DisplayName.

#### HealthDisplayDistance

```luau
Avatar.HealthDisplayDistance: number
```

Its Health's HealthDisplayDistance.

### Events

#### MoveToFinished

```luau
Avatar.MoveToFinished: Signal
```

Fires when a MoveTo ends. The handler gets true if the character got there, or false if it couldn't (no path on the navigation mesh, 8 seconds passed, or it died).

#### StateChanged

```luau
Avatar.StateChanged: Signal
```

Fires when the character's state changes. The handler gets the old and new `Enum.HumanoidStateType`: Running, Jumping, Freefall, Landed (for the frame it lands), Seated, Swimming (in water deeper than its controller's SwimDepth), Climbing (on a ladder or, with WallClimb, a wall; hanging from a ledge or mantling), Ragdoll or Dead. While it slides down a steep slope (SlopeSlide) it is Running, and an Animator with a Slide state plays it.

#### Died

```luau
Avatar.Died: Signal
```

Fires once when the character's Health reaches 0, after the Health's own Died and StateChanged to Dead. By then the controller has stopped and RagdollOnDeath and BreakJointsOnDeath are done.

```lua
local humanoid = world.Hero:WaitForChild("Avatar")
humanoid.Died:Connect(function()
	print("Game over")
end)
```

### Functions

#### MoveTo

```luau
Avatar:MoveTo(position: Vector3, part: (Part | MeshPart)?): ()
```

Walks the character to `position` along a path on the navigation mesh, by its controller's MoveDirection, and fires MoveToFinished(true) when it's there (within half a unit across the ground), or MoveToFinished(false) if there's no path, 8 seconds pass or it dies. With `part`, it walks to the place `position` was relative to the part, as the part moves. A new MoveTo, or Move, replaces it.

```lua
local guard = world.Guard.Avatar
guard:MoveTo(world.Gate.Position)
guard.MoveToFinished:Wait()
print("The guard reached the gate")
```

#### Move

```luau
Avatar:Move(direction: Vector3, relativeToCamera: boolean?): ()
```

Sets the controller's MoveDirection to `direction` across the ground (relative to where the camera looks if `relativeToCamera`, on the client), and stops any MoveTo. A zero vector stops.

#### Jump

```luau
Avatar:Jump(): ()
```

Jumps once from the ground (the controller's Jump).

#### TakeDamage

```luau
Avatar:TakeDamage(amount: number, source: Instance?): ()
```

Its Health's TakeDamage(amount, source).

```lua
local lava = world.Lava
lava.Touched:Connect(function(other)
	local humanoid = other.Parent:FindFirstChildOfClass("Avatar")
	if humanoid then
		humanoid:TakeDamage(10)
	end
end)
```

#### EquipTool

```luau
Avatar:EquipTool(tool: Tool): ()
```

Puts `tool` in the character's Inventory (an error if it's full) and in its hand.

#### UnequipTools

```luau
Avatar:UnequipTools(): ()
```

Puts away the Tool in hand (its Inventory's UnequipAll).

#### GetState

```luau
Avatar:GetState(): EnumItem
```

The character's state, as of the last frame (Running before the first).

#### ChangeState

```luau
Avatar:ChangeState(state: EnumItem): ()
```

Asks for a state: Running stands it up (off a Seat, out of PlatformStand, its Ragdolls off), Jumping jumps, Ragdoll turns its Ragdolls on, and Dead sets its Health to 0. The others follow the character and are an error.

#### ApplyDescription

```luau
Avatar:ApplyDescription(description: AvatarLook): ()
```

Makes the character look like `description`: its body takes the description's shape, the parts it wears are put on inside its `Body` (and those it no longer wears taken off), and its body sliders and material values are set. The character keeps a copy inside the Avatar, which is applied again wherever the world is loaded or replicated. An item that can't be worn is left out with a warning. An error, changing nothing, if the Avatar isn't in a character's Model, the character has no skinned `Body`, or the project's character library (`assets/characters/`) hasn't the description's base model.

```lua
local Players = game:GetService("Players")
Players.PlayerAdded:Connect(function(player)
	player.CharacterAdded:Connect(function(character)
		local description = Instance.new("AvatarLook")
		description:SetItem("hair", "axcenity/hair-bob")
		description:SetParameter("height", 1.1)
		character:WaitForChild("Avatar"):ApplyDescription(description)
	end)
end)
```

#### GetAppliedDescription

```luau
Avatar:GetAppliedDescription(): AvatarLook?
```

A new copy of the description the character has applied, with no Parent, or nil if it has none. Change it and call ApplyDescription to change the character.

