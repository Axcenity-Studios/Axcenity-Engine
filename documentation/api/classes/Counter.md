---
description: "A text label that counts a player stat, such as the Coins Pickups add to, as \"Coins 3 / 10\"."
---

# Counter

```luau
Instance.new("Counter")
```

A text label that counts a player stat, such as the Coins Pickups add to, as "Coins 3 / 10". The server works out its Total (every Pickup of its Stat, or GoalNumber) and who reaches it first (ReachedBy, firing GoalReached); each player's device shows their own count, then Message to the player who reached the goal and who did to everyone else. It's styled like a TextLabel.

It also has every member of [Instance](Instance.md).

### Properties

#### Class

```luau
Counter.Class: string
```

Space-separated CSS class names used to style this UI Instance.

#### Id

```luau
Counter.Id: string
```

The CSS identifier used to style this UI Instance.

#### Position

```luau
Counter.Position: Span2
```

The top-left position relative to the parent, in scale and pixel offsets.

#### Size

```luau
Counter.Size: Span2
```

The size relative to the parent, in scale and pixel offsets.

#### BackgroundColor

```luau
Counter.BackgroundColor: Color
```

The label's background color.

#### BackgroundTransparency

```luau
Counter.BackgroundTransparency: number
```

The background opacity: 0 is opaque and 1 is transparent.

#### Text

```luau
Counter.Text: string
```

The text to display. With a TextKey, this is the source text, shown when the string table has no value for it.

#### TextKey

```luau
Counter.TextKey: string
```

A key in the project's string table, such as "menu.play": shows its value in LocalizationService.Language instead of Text. Empty, or a key or language with no value, shows Text.

#### TextColor

```luau
Counter.TextColor: Color
```

The text color.

#### TextSize

```luau
Counter.TextSize: number
```

The text size in pixels.

#### TextTransparency

```luau
Counter.TextTransparency: number
```

How see-through its text is, from 0 (solid) to 1 (invisible); its outline and shadows fade with it. The background and picture keep their own transparency, and CSS opacity still fades the whole element.

#### TextScaled

```luau
Counter.TextScaled: boolean
```

If true, the text is drawn at the largest size up to TextSize (or CSS font-size) that fits its box.

#### RichText

```luau
Counter.RichText: boolean
```

If true, tags in Text style parts of it: <b>, <i>, <u>, <s>, <font color size face weight>, <stroke color thickness>, <uc> and <br/>. Write &lt; and &amp; for < and &.

#### Visible

```luau
Counter.Visible: boolean
```

If false, this label is hidden.

#### Interactable

```luau
Counter.Interactable: boolean
```

If false, it takes no hover or clicks (a button doesn't fire Activated, a text box can't be typed in) and CSS :disabled styles it.

#### Tooltip

```luau
Counter.Tooltip: string
```

Text shown in a small box near the pointer after a short hover. Empty shows none. Style the box with a CSS Tooltip rule, such as #play Tooltip.

#### ZIndex

```luau
Counter.ZIndex: number
```

Its place among its siblings: higher is drawn over lower and takes the pointer first, and equal ones keep their order in the tree. CSS `z-index` wins over it. Whole numbers; 1 by default.

#### Rotation

```luau
Counter.Rotation: number
```

Degrees clockwise: it and everything in it are drawn turned around its middle, and clicks hit the turned shape. Layout doesn't change, so its Position and Size are those of the upright box. 0 by default.

#### Stat

```luau
Counter.Stat: string
```

The player stat it counts: the Stat of the Pickups it counts, such as "Coins".

#### Label

```luau
Counter.Label: string
```

The word shown before the count, as in "Coins 3 / 10".

#### Goal

```luau
Counter.Goal: any
```

What it counts to: AllOfThem, every Pickup of its Stat in the world (they must all be gone at once, so Pickups that come back need a number), or Number, GoalNumber.

#### GoalNumber

```luau
Counter.GoalNumber: number
```

The goal while Goal is Number: the first player whose stat gets there reaches it.

#### AtGoal

```luau
Counter.AtGoal: any
```

What it does when a player reaches the goal: Nothing, or ShowMessage, which shows Message to that player and "<name> reached the goal" to everyone else.

#### Message

```luau
Counter.Message: string
```

What the player who reached the goal sees, while AtGoal is ShowMessage.

#### Total

```luau
Counter.Total: number
```

Read-only: the goal now, worked out by the server (the number of Pickups of its Stat with AllOfThem); 0 for none.

#### ReachedBy

```luau
Counter.ReachedBy: Instance?
```

Read-only: the Player who reached the goal first, or nil until someone has. With AllOfThem, whoever collected the most once they're all gone.

#### Selectable

```luau
Counter.Selectable: boolean
```

If true, keyboard and controller navigation can focus it (CSS :focus). On by default for buttons, text boxes, sliders, toggles and dropdowns.

#### NextSelectionUp

```luau
Counter.NextSelectionUp: string
```

The Id of the element focus moves to when up is pressed while this is focused. Empty picks the nearest selectable element that way.

#### NextSelectionDown

```luau
Counter.NextSelectionDown: string
```

The Id of the element focus moves to when down is pressed while this is focused. Empty picks the nearest selectable element that way.

#### NextSelectionLeft

```luau
Counter.NextSelectionLeft: string
```

The Id of the element focus moves to when left is pressed while this is focused. Empty picks the nearest selectable element that way.

#### NextSelectionRight

```luau
Counter.NextSelectionRight: string
```

The Id of the element focus moves to when right is pressed while this is focused. Empty picks the nearest selectable element that way.

#### AccessibleName

```luau
Counter.AccessibleName: string
```

The name navigation and scripts use for it, such as one a screen reader would say. Empty uses its Name; reading it from a script gives the name in use.

### Events

#### GoalReached

```luau
Counter.GoalReached: Signal
```

Fires once on the server with the Player who reached the goal first.

#### MouseEnter

```luau
Counter.MouseEnter: Signal
```

Fires when the pointer comes onto this element: the topmost visible, interactable element under it, as CSS :hover follows. The handler gets no arguments; ClientScripts only.

#### MouseLeave

```luau
Counter.MouseLeave: Signal
```

Fires when the pointer goes off this element (or something else comes on top of it under the pointer). The handler gets no arguments; ClientScripts only.

