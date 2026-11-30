---
description: "A bar filled as far as Value is from MinValue to MaxValue, for health, loading and the like."
---

# ProgressBar

```luau
Instance.new("ProgressBar")
```

A bar filled as far as Value is from MinValue to MaxValue, for health, loading and the like. Display only; style the filled part with ::fill.

It also has every member of [Instance](Instance.md).

### Properties

#### Class

```luau
ProgressBar.Class: string
```

Space-separated CSS class names used to style this UI Instance.

#### Id

```luau
ProgressBar.Id: string
```

The CSS identifier used to style this UI Instance.

#### Position

```luau
ProgressBar.Position: UDim2
```

The top-left position relative to the parent, in scale and pixel offsets.

#### Size

```luau
ProgressBar.Size: UDim2
```

The size relative to the parent, in scale and pixel offsets.

#### BackgroundColor3

```luau
ProgressBar.BackgroundColor3: Color3
```

The background color behind its parts.

#### BackgroundTransparency

```luau
ProgressBar.BackgroundTransparency: number
```

The background opacity: 0 is opaque and 1 is transparent.

#### Visible

```luau
ProgressBar.Visible: boolean
```

If false, it's hidden.

#### Interactable

```luau
ProgressBar.Interactable: boolean
```

If false, the pointer can't change it, it takes no hover, and CSS :disabled styles it. Scripts can still set its Value.

#### Tooltip

```luau
ProgressBar.Tooltip: string
```

Text shown in a small box near the pointer after a short hover. Empty shows none. Style the box with a CSS Tooltip rule, such as #play Tooltip.

#### ZIndex

```luau
ProgressBar.ZIndex: number
```

Its place among its siblings: higher is drawn over lower and takes the pointer first, and equal ones keep their order in the tree. CSS `z-index` wins over it. Whole numbers; 1 by default.

#### Rotation

```luau
ProgressBar.Rotation: number
```

Degrees clockwise: it's drawn turned around its middle, and clicks hit the turned shape. Layout doesn't change, so its Position and Size are those of the upright box. 0 by default.

#### Value

```luau
ProgressBar.Value: number
```

How far along it is, from MinValue (empty) to MaxValue (full). Setting it fires ValueChanged.

#### MinValue

```luau
ProgressBar.MinValue: number
```

The Value at which it's empty.

#### MaxValue

```luau
ProgressBar.MaxValue: number
```

The Value at which it's full.

#### Orientation

```luau
ProgressBar.Orientation: string
```

"Horizontal" (fills from the left) or "Vertical" (fills from the bottom). Style the filled part with CSS ProgressBar::fill, which can be a linear-gradient.

#### Shape

```luau
ProgressBar.Shape: string
```

"Bar" (a filled track) or "Ring" (a circle that fills clockwise from the top). A ring's track is the ProgressBar's background colour and its thickness is the width of CSS ProgressBar::fill.

#### Indeterminate

```luau
ProgressBar.Indeterminate: boolean
```

On, it shows work going on without saying how far: a piece of fill slides along the bar or spins round the ring, whatever Value is. Turn it off and set Value once you know how far along the work is.

#### Selectable

```luau
ProgressBar.Selectable: boolean
```

If true, keyboard and controller navigation can focus it (CSS :focus). On by default for buttons, text boxes, sliders, toggles and dropdowns.

#### NextSelectionUp

```luau
ProgressBar.NextSelectionUp: string
```

The Id of the element focus moves to when up is pressed while this is focused. Empty picks the nearest selectable element that way.

#### NextSelectionDown

```luau
ProgressBar.NextSelectionDown: string
```

The Id of the element focus moves to when down is pressed while this is focused. Empty picks the nearest selectable element that way.

#### NextSelectionLeft

```luau
ProgressBar.NextSelectionLeft: string
```

The Id of the element focus moves to when left is pressed while this is focused. Empty picks the nearest selectable element that way.

#### NextSelectionRight

```luau
ProgressBar.NextSelectionRight: string
```

The Id of the element focus moves to when right is pressed while this is focused. Empty picks the nearest selectable element that way.

#### AccessibleName

```luau
ProgressBar.AccessibleName: string
```

The name navigation and scripts use for it, such as one a screen reader would say. Empty uses its Name; reading it from a script gives the name in use.

### Events

#### ValueChanged

```luau
ProgressBar.ValueChanged: Signal
```

Fires each time Value changes, from the pointer or a script, with the new Value.

#### MouseEnter

```luau
ProgressBar.MouseEnter: Signal
```

Fires when the pointer comes onto this element: the topmost visible, interactable element under it, as CSS :hover follows. The handler gets no arguments; LocalScripts only.

#### MouseLeave

```luau
ProgressBar.MouseLeave: Signal
```

Fires when the pointer goes off this element (or something else comes on top of it under the pointer). The handler gets no arguments; LocalScripts only.

### Functions

#### Track

```luau
ProgressBar:Track(steps: (number | {string} | ProgressTracker)?, label: Instance?): ProgressTracker
```

Makes the bar follow work and returns its ProgressTracker: `steps` is a total (`bar:Track(10)`), a list of step names (`bar:Track({"Map", "Sounds", "Players"})`), nothing while the total isn't known (the bar is Indeterminate until it is), or another tracker, to follow that one too. `label`, a TextLabel or TextButton, shows the step and how far ("Sounds… 50%"), then Done, or why it failed. The bar's Value goes from its MinValue to its MaxValue. It stops following whatever it followed before.

```lua
local loading = script.Parent.Loading
local tracker = loading.Bar:Track({"Map", "Sounds", "Players"}, loading.Status)
tracker:Run({
	{"Map", function() task.wait(1) end},
	{"Sounds", function() task.wait(0.5) end},
	{"Players", function() task.wait(0.5) end},
})
loading.Visible = false
```

#### Bind

```luau
ProgressBar:Bind(instance: Instance, property: string, maxProperty: string?): ()
```

Makes the bar show a number property of `instance` and keep showing it as it changes, and with `maxProperty` take its MaxValue from another: `bar:Bind(humanoid, "Health", "MaxHealth")`, `bar:Bind(player.leaderstats.XP, "Value")`. It stops following whatever it followed before.

```lua
local humanoid = game.Players.LocalPlayer.Character:WaitForChild("Humanoid")
script.Parent.HealthBar:Bind(humanoid, "Health", "MaxHealth")
```

#### Watch

```luau
ProgressBar:Watch(event: Signal, count: number, label: Instance?): ProgressTracker
```

Makes the bar fill a step each time `event` fires, full after `count` times, and returns the ProgressTracker counting them: `bar:Watch(remote.OnClientEvent, 5)`. `label` shows how far, as with Track. It stops listening once full.

```lua
local coinCollected = game.ReplicatedStorage.CoinCollected
local tracker = script.Parent.Coins:Watch(coinCollected.OnClientEvent, 10)
tracker.Completed:Connect(function()
	print("All coins found!")
end)
```

#### Unbind

```luau
ProgressBar:Unbind(): ()
```

Stops the bar following what Track, Bind or Watch gave it; it stays where it is.

