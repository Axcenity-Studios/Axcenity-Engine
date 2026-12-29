---
description: "A prompt to do something, under a part or an Attachment."
---

# InteractPrompt

```luau
Instance.new("InteractPrompt")
```

A prompt to do something, under a part or an Attachment. When the player character is within MaxActivationDistance (and, with RequiresLineOfSight, nothing solid is between them), the nearest prompt for its Action shows ActionText · ObjectText over it with the bound key or controller button, and holding that action for HoldDuration seconds fires Triggered. Styled in CSS as `InteractPrompt`, with `::key` and `::ring`.

It also has every member of [Instance](Instance.md).

### Properties

#### ActionText

```luau
InteractPrompt.ActionText: string
```

What it does, such as "Open", shown in the prompt before ObjectText.

#### ObjectText

```luau
InteractPrompt.ObjectText: string
```

What it does it to, such as "Door": the prompt shows "Open · Door". Empty shows ActionText alone.

#### Action

```luau
InteractPrompt.Action: string
```

The input map action that uses it: Interact (E, or X on a controller) by default. The prompt shows the key, or the controller button once a controller was used last, with the player's rebinds.

#### HoldDuration

```luau
InteractPrompt.HoldDuration: number
```

Seconds the action is held before Triggered fires; the prompt's ring fills meanwhile. 0 triggers on the press.

```lua
local prompt = world.Chest.InteractPrompt
prompt.ActionText = "Open"
prompt.HoldDuration = 1.5 -- hold the key for a second and a half
prompt.Triggered:Connect(function(player)
	print(player.Name, "opened the chest")
end)
```

#### MaxActivationDistance

```luau
InteractPrompt.MaxActivationDistance: number
```

Units from the middle of the player character (or the camera, with no character) it shows within.

#### RequiresLineOfSight

```luau
InteractPrompt.RequiresLineOfSight: boolean
```

If true, it doesn't show while a part that can be hit by queries is between it and the character. Its own part and the character don't count.

#### Enabled

```luau
InteractPrompt.Enabled: boolean
```

If false, it never shows, and one showing hides.

#### Exclusivity

```luau
InteractPrompt.Exclusivity: EnumProximityPromptExclusivity | "OnePerButton" | "OneGlobally" | "AlwaysShow"
```

`Enum.ProximityPromptExclusivity`: OnePerButton shows the nearest prompt for each action, OneGlobally the nearest of all, and AlwaysShow shows this one whenever it's in reach.

#### Dialogue

```luau
InteractPrompt.Dialogue: string
```

A dialogue file (`assets/dialogue/Farmer.dialogue.json`) it starts when triggered, with no script, said by the Model it's in. Empty starts none.

#### PromptStyle

```luau
InteractPrompt.PromptStyle: Instance?
```

The PromptStyle it's drawn with. None (the default) uses the first PromptStyle in the game, or the standard look when there's none.

### Events

#### Triggered

```luau
InteractPrompt.Triggered: Signal
```

Fires with the Player when the action is pressed on a showing prompt (HoldDuration 0) or held for HoldDuration. Once per press: hold on and it doesn't fire again.

```lua
local prompt = world.Door.InteractPrompt
prompt.Triggered:Connect(function(player)
	world.Door.CanCollide = false
end)
```

#### TriggerEnded

```luau
InteractPrompt.TriggerEnded: Signal
```

Fires with the Player when the action that triggered it is let go, or the prompt hides.

#### PromptShown

```luau
InteractPrompt.PromptShown: Signal
```

Fires when the prompt starts showing.

#### PromptHidden

```luau
InteractPrompt.PromptHidden: Signal
```

Fires when the prompt stops showing: out of reach, out of sight, Enabled off, or another is nearer.

#### PromptButtonHoldBegan

```luau
InteractPrompt.PromptButtonHoldBegan: Signal
```

Fires with the Player when the action is pressed on a showing prompt whose HoldDuration is above 0.

#### PromptButtonHoldEnded

```luau
InteractPrompt.PromptButtonHoldEnded: Signal
```

Fires with the Player when a hold ends: let go early, the prompt hid, or HoldDuration was reached (just before Triggered).

