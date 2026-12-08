---
description: "A game played in a VR headset, from game:GetService(\"XRService\")."
---

# XRService

A game played in a VR headset, from `game:GetService("XRService")`. ClientScripts only: the headset is on the player's own head. `Enabled` says whether the game is in one now; the transforms are where the player's head and hands are in the world this frame; `Vibrate` buzzes a controller. The engine moves the player itself, by teleport or smoothly on the stick, and turns them with the other stick: `MoveMode` and `TurnMode` choose how, and `MovementEnabled = false` turns that off for a game that moves its player another way. The controllers are also the game's gamepad, so the input map's gamepad bindings and InputService read their sticks, triggers and buttons. Outside a headset the service is there all the same: `Enabled` is false, the transforms are nil and `Vibrate` does nothing, so one script serves both.

### Properties

#### Enabled

```luau
XRService.Enabled: boolean
```

Read only. Whether the game is being played in a VR headset (the same as `UserGameSettings.XRActive`).

#### MoveMode

```luau
XRService.MoveMode: EnumXRMoveMode
```

How the move stick moves the player: Teleport (point an arc at where to stand, turn the stick to choose the way to face, let go to be there) or Smooth (walk on the stick). It is the player's own setting, the same one as `UserGameSettings.XRMoveMode` and the game menu's VR page: a change holds at once and is kept on their computer, and nil goes back to Teleport.

```lua
-- In a ClientScript: start this game on smooth movement, turning smoothly.
local XR = game:GetService("XRService")
if XR.Enabled then
	XR.MoveMode = Enum.XRMoveMode.Smooth
	XR.TurnMode = Enum.XRTurnMode.Smooth
end
```

#### TurnMode

```luau
XRService.TurnMode: EnumXRTurnMode
```

How the turn stick turns the player: Snap (a fixed angle at a flick) or Smooth (round while it's held). The player's own setting, the same one as `UserGameSettings.XRTurnMode`; nil goes back to Snap.

#### MovementEnabled

```luau
XRService.MovementEnabled: boolean
```

Whether the engine's own moving and turning in a headset is on. True as a game starts. Set it false to move the player yourself, or to hold them still for a moment: the sticks then do nothing by themselves (scripts still read them as the gamepad's), while walking about the real room still moves the character. It is the game's, not the player's, and isn't kept.

#### Teleported

```luau
XRService.Teleported: Signal
```

Fires when the built-in teleport has moved the player, with where their feet now are: `function(position: Vector3) ... end`.

```lua
-- In a ClientScript: after each teleport, say where the player stands.
local XR = game:GetService("XRService")
XR.Teleported:Connect(function(position)
	print("Now standing at", position)
end)
```

### Functions

#### GetHeadTransform

```luau
XRService:GetHeadTransform(): Transform?
```

Where the player's head is in the world this frame (the point between their eyes; -Z is the way they look), or nil outside a headset or while the headset has lost tracking.

#### GetHandTransform

```luau
XRService:GetHandTransform(hand: EnumXRHand): Transform?
```

Where `hand` is in the world this frame: the grip of the controller it holds (in the closed hand, where a held thing sits), or its palm when the headset tracks the bare hand. Nil outside a headset or while that hand isn't tracked. `XRService:GetHandTransform(Enum.XRHand.Right)`.

```lua
-- In a ClientScript: a ball that follows the right hand in VR.
local XR = game:GetService("XRService")
local ball = World:WaitForChild("Ball")
game:GetService("RunService").Update:Connect(function()
	local hand = XR:GetHandTransform(Enum.XRHand.Right)
	if hand then
		ball.Transform = hand
	end
end)
```

#### GetAimTransform

```luau
XRService:GetAimTransform(hand: EnumXRHand): Transform?
```

Where `hand`'s controller points this frame: a Transform at the controller looking along its aim (-Z), for pointing at things and shooting. Nil outside a headset, while the controller isn't tracked, and for a bare hand.

#### Vibrate

```luau
XRService:Vibrate(hand: EnumXRHand, strength: number?, seconds: number?): ()
```

Buzzes the controller in `hand`: `strength` from 0 to 1 (0.5 when left out) for `seconds` (0.1 when left out, 2 at most). Does nothing outside a headset.

```lua
-- In a ClientScript: a short buzz in the hand that picked something up.
local XR = game:GetService("XRService")
XR:Vibrate(Enum.XRHand.Right, 0.5, 0.1)
```

