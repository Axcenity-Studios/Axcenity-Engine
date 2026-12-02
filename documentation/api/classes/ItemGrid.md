---
description: "The slots of an ItemContainer, drawn from this device's item records: each record's icon (or name), count and durability, or an equipment container's named slots."
---

# ItemGrid

```luau
Instance.new("ItemGrid")
```

The slots of an ItemContainer, drawn from this device's item records: each record's icon (or name), count and durability, or an equipment container's named slots. Items are dragged between grids. Style a cell with ::slot (its border takes the --rarity-<rarity> colour), the count with ::count and the durability bar with ::fill.

It also has every member of [Instance](Instance.md).

### Properties

#### Class

```luau
ItemGrid.Class: string
```

Space-separated CSS class names used to style this UI Instance.

#### Id

```luau
ItemGrid.Id: string
```

The CSS identifier used to style this UI Instance.

#### Position

```luau
ItemGrid.Position: Span2
```

The top-left position relative to the parent, in scale and pixel offsets.

#### Size

```luau
ItemGrid.Size: Span2
```

The size relative to the parent, in scale and pixel offsets.

#### BackgroundColor

```luau
ItemGrid.BackgroundColor: Color
```

The background color behind its parts.

#### BackgroundTransparency

```luau
ItemGrid.BackgroundTransparency: number
```

The background opacity: 0 is opaque and 1 is transparent.

#### Visible

```luau
ItemGrid.Visible: boolean
```

If false, it's hidden.

#### Interactable

```luau
ItemGrid.Interactable: boolean
```

If false, items can't be dragged from or onto it and it takes no hover; CSS :disabled styles it.

#### Tooltip

```luau
ItemGrid.Tooltip: string
```

Text shown in a small box near the pointer after a short hover. Empty shows none. Style the box with a CSS Tooltip rule, such as #play Tooltip.

#### ZIndex

```luau
ItemGrid.ZIndex: number
```

Its place among its siblings: higher is drawn over lower and takes the pointer first, and equal ones keep their order in the tree. CSS `z-index` wins over it. Whole numbers; 1 by default.

#### Rotation

```luau
ItemGrid.Rotation: number
```

Degrees clockwise: it's drawn turned around its middle, and clicks hit the turned shape. Layout doesn't change, so its Position and Size are those of the upright box. 0 by default.

#### Container

```luau
ItemGrid.Container: Instance?
```

The ItemContainer it shows. Empty: the local player's container named ContainerName, found on each device.

#### ContainerName

```luau
ItemGrid.ContainerName: string
```

With no Container, it shows the local Player's child with this name ("Backpack" by default), so one Screen shows each player their own.

#### MovesItems

```luau
ItemGrid.MovesItems: boolean
```

If true (the default), an item dropped on it asks the server to move it there: RequestMove from another grid, RequestSwap within one, RequestEquip onto equipment and RequestUnequip off it. Off, only ItemDropped fires, for the game to handle.

#### Selectable

```luau
ItemGrid.Selectable: boolean
```

If true, keyboard and controller navigation can focus it (CSS :focus). On by default for buttons, text boxes, sliders, toggles and dropdowns.

#### NextSelectionUp

```luau
ItemGrid.NextSelectionUp: string
```

The Id of the element focus moves to when up is pressed while this is focused. Empty picks the nearest selectable element that way.

#### NextSelectionDown

```luau
ItemGrid.NextSelectionDown: string
```

The Id of the element focus moves to when down is pressed while this is focused. Empty picks the nearest selectable element that way.

#### NextSelectionLeft

```luau
ItemGrid.NextSelectionLeft: string
```

The Id of the element focus moves to when left is pressed while this is focused. Empty picks the nearest selectable element that way.

#### NextSelectionRight

```luau
ItemGrid.NextSelectionRight: string
```

The Id of the element focus moves to when right is pressed while this is focused. Empty picks the nearest selectable element that way.

#### AccessibleName

```luau
ItemGrid.AccessibleName: string
```

The name navigation and scripts use for it, such as one a screen reader would say. Empty uses its Name; reading it from a script gives the name in use.

### Events

#### ItemDropped

```luau
ItemGrid.ItemDropped: Signal
```

Fires in ClientScripts when an item is dragged onto it from an ItemGrid (this one too), with the record's Id, the grid it came from and the cell it was dropped on (from 1). With MovesItems on, the move has already been asked for.

#### MouseEnter

```luau
ItemGrid.MouseEnter: Signal
```

Fires when the pointer comes onto this element: the topmost visible, interactable element under it, as CSS :hover follows. The handler gets no arguments; ClientScripts only.

#### MouseLeave

```luau
ItemGrid.MouseLeave: Signal
```

Fires when the pointer goes off this element (or something else comes on top of it under the pointer). The handler gets no arguments; ClientScripts only.

