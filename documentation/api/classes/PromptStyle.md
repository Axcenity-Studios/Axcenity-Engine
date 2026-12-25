---
description: "How InteractPrompts look: a template to adjust in the Properties panel, no CSS needed."
---

# PromptStyle

```luau
Instance.new("PromptStyle")
```

How InteractPrompts look: a template to adjust in the Properties panel, no CSS needed. The first PromptStyle in the game styles every prompt that doesn't name its own in its PromptStyle property, floor plan doors' and windows' prompts included. Size scales the whole prompt, Placement and Offset set where it shows, ShowBackground and ShowObjectText what it shows, and the colours its box, text, key and hold ring. Put it anywhere, such as in StarterGui; a project's CSS (`InteractPrompt` rules) still wins over it.

It also has every member of [Instance](Instance.md).

### Properties

#### Size

```luau
PromptStyle.Size: number
```

How big the whole prompt is, its text, key and box together: 1 is the standard size, 0.5 half and 2 twice (from 0.25 to 4). Players' text size setting scales it too.

#### Placement

```luau
PromptStyle.Placement: EnumPromptPlacement | "OnObject" | "BelowCenter" | "Bottom"
```

`Enum.PromptPlacement`: OnObject (the default) shows each prompt over its part; BelowCenter shows it just under the middle of the screen, where the crosshair is; Bottom near the bottom of the screen. Prompts placed on the screen stack when more than one shows.

#### Offset

```luau
PromptStyle.Offset: Vector2
```

Pixels the prompt is moved from where Placement puts it: X to the right, Y down (scaled by Size). Move it off a door's middle so it doesn't cover the view.

#### ShowBackground

```luau
PromptStyle.ShowBackground: boolean
```

If true (the default), a rounded box is drawn behind the key and text. Off shows the key and text on their own.

#### BackgroundColor

```luau
PromptStyle.BackgroundColor: Color
```

The colour of the box behind the prompt.

#### BackgroundTransparency

```luau
PromptStyle.BackgroundTransparency: number
```

How see-through the box is: 0 solid, 1 invisible.

#### CornerRadius

```luau
PromptStyle.CornerRadius: number
```

Pixels the box's corners are rounded by, at Size 1.

#### ShowObjectText

```luau
PromptStyle.ShowObjectText: boolean
```

If true (the default), the prompt says its ObjectText after its ActionText ("Open · Door"); off, only the ActionText ("Open").

#### TextColor

```luau
PromptStyle.TextColor: Color
```

The colour of the prompt's text.

#### KeyColor

```luau
PromptStyle.KeyColor: Color
```

The colour of the round cap the key or button is shown in.

#### KeyTextColor

```luau
PromptStyle.KeyTextColor: Color
```

The colour of the key's letter on its cap.

#### RingColor

```luau
PromptStyle.RingColor: Color
```

The colour of the ring round the key that fills while it's held (for a prompt with a HoldDuration).

