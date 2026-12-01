---
description: "A Panel that scrolls: its children sit on a canvas (CanvasSize) bigger than the frame, moved by CanvasPosition with the wheel, its scroll bars or a drag."
---

# ScrollPanel

```luau
Instance.new("ScrollPanel")
```

A Panel that scrolls: its children sit on a canvas (CanvasSize) bigger than the frame, moved by CanvasPosition with the wheel, its scroll bars or a drag. Only what's inside the frame shows and takes clicks.

It also has every member of [Instance](Instance.md).

### Properties

#### Class

```luau
ScrollPanel.Class: string
```

Space-separated CSS class names used to style this UI Instance.

#### Id

```luau
ScrollPanel.Id: string
```

The CSS identifier used to style this UI Instance.

#### Theme

```luau
ScrollPanel.Theme: string
```

The UI kit theme it and everything inside it are drawn in: a built-in preset (Axcenity, Daylight, Midnight, Ember, Forest, Ocean, Candy, Arcade, Parchment, Terminal, Frost, Royal) or the name of a project's own `.theme-name` rule (`"Night Sky"` is `.theme-night-sky`). Inside it, the kit's component classes (`btn primary`, `card`, `progress`…) style elements. Empty uses the theme of the nearest ancestor that has one, and with none the kit doesn't apply. Set it from a script to switch the look at once.

#### Position

```luau
ScrollPanel.Position: Span2
```

The top-left position relative to the parent, in scale and pixel offsets.

#### Size

```luau
ScrollPanel.Size: Span2
```

The size of the window onto the canvas, relative to the parent, in scale and pixel offsets.

#### BackgroundColor

```luau
ScrollPanel.BackgroundColor: Color
```

The frame's background color.

#### BackgroundTransparency

```luau
ScrollPanel.BackgroundTransparency: number
```

The background opacity: 0 is opaque and 1 is transparent.

#### Visible

```luau
ScrollPanel.Visible: boolean
```

If false, this frame and its children are hidden.

#### Interactable

```luau
ScrollPanel.Interactable: boolean
```

If false, it takes no hover or clicks and CSS :disabled styles it.

#### Tooltip

```luau
ScrollPanel.Tooltip: string
```

Text shown in a small box near the pointer after a short hover. Empty shows none. Style the box with a CSS Tooltip rule, such as #play Tooltip.

#### ZIndex

```luau
ScrollPanel.ZIndex: number
```

Its place among its siblings: higher is drawn over lower and takes the pointer first, and equal ones keep their order in the tree. CSS `z-index` wins over it. Whole numbers; 1 by default.

#### Rotation

```luau
ScrollPanel.Rotation: number
```

Degrees clockwise: it and everything in it are drawn turned around its middle, and clicks hit the turned shape. Layout doesn't change, so its Position and Size are those of the upright box. 0 by default.

#### CanvasSize

```luau
ScrollPanel.CanvasSize: Span2
```

The area the children are laid out on: scale of the frame's own size plus pixels. It's never smaller than the frame. The default, 2 scale down, is twice as tall as the frame.

#### CanvasPosition

```luau
ScrollPanel.CanvasPosition: Vector2
```

How far the canvas is scrolled, in pixels from its top left: `Vector2.new(0, 120)` is 120 pixels down. Kept between 0 and as far as the canvas goes. The wheel, the scroll bars and dragging the content set it.

#### ScrollingDirection

```luau
ScrollPanel.ScrollingDirection: string
```

Which ways it scrolls: "X" (across), "Y" (up and down) or "XY" (both).

#### ScrollBarThickness

```luau
ScrollPanel.ScrollBarThickness: number
```

How thick the scroll bars are, in pixels; 0 hides them. Style them with CSS: ScrollPanel::scrollbar for the track and ::thumb for the part you drag.

#### AutomaticCanvasSize

```luau
ScrollPanel.AutomaticCanvasSize: string
```

"None", "X", "Y" or "XY": the canvas grows that way to fit the children, past CanvasSize.

#### Selectable

```luau
ScrollPanel.Selectable: boolean
```

If true, keyboard and controller navigation can focus it (CSS :focus). On by default for buttons, text boxes, sliders, toggles and dropdowns.

#### NextSelectionUp

```luau
ScrollPanel.NextSelectionUp: string
```

The Id of the element focus moves to when up is pressed while this is focused. Empty picks the nearest selectable element that way.

#### NextSelectionDown

```luau
ScrollPanel.NextSelectionDown: string
```

The Id of the element focus moves to when down is pressed while this is focused. Empty picks the nearest selectable element that way.

#### NextSelectionLeft

```luau
ScrollPanel.NextSelectionLeft: string
```

The Id of the element focus moves to when left is pressed while this is focused. Empty picks the nearest selectable element that way.

#### NextSelectionRight

```luau
ScrollPanel.NextSelectionRight: string
```

The Id of the element focus moves to when right is pressed while this is focused. Empty picks the nearest selectable element that way.

#### AccessibleName

```luau
ScrollPanel.AccessibleName: string
```

The name navigation and scripts use for it, such as one a screen reader would say. Empty uses its Name; reading it from a script gives the name in use.

### Events

#### MouseEnter

```luau
ScrollPanel.MouseEnter: Signal
```

Fires when the pointer comes onto this element: the topmost visible, interactable element under it, as CSS :hover follows. The handler gets no arguments; ClientScripts only.

#### MouseLeave

```luau
ScrollPanel.MouseLeave: Signal
```

Fires when the pointer goes off this element (or something else comes on top of it under the pointer). The handler gets no arguments; ClientScripts only.

