---
description: "The on-screen UI root, usually inside the World."
---

# Screen

```luau
Instance.new("Screen")
```

The on-screen UI root, usually inside the World.

It also has every member of [Instance](Instance.md).

### Properties

#### Class

```luau
Screen.Class: string
```

Space-separated CSS class names used to style this UI Instance.

#### Id

```luau
Screen.Id: string
```

The CSS identifier used to style this UI Instance.

#### Theme

```luau
Screen.Theme: string
```

The UI kit theme it and everything inside it are drawn in: a built-in preset (Axcenity, Daylight, Midnight, Ember, Forest, Ocean, Candy, Arcade, Parchment, Terminal, Frost, Royal) or the name of a project's own `.theme-name` rule (`"Night Sky"` is `.theme-night-sky`). Inside it, the kit's component classes (`btn primary`, `card`, `progress`…) style elements. Empty uses the theme of the nearest ancestor that has one, and with none the kit doesn't apply. Set it from a script to switch the look at once.

#### Enabled

```luau
Screen.Enabled: boolean
```

If true, the UI in this Screen is drawn.

#### ScaleMode

```luau
Screen.ScaleMode: string
```

Fixed keeps positions and sizes as authored. Fit lays this Screen out at DesignWidth by DesignHeight, then scales it uniformly so it stays proportional and inside the screen. Scale scales it the same way but lays it out over the whole screen, so elements anchored to an edge stay there.

#### DesignWidth

```luau
Screen.DesignWidth: number
```

The width, in pixels, this Screen is designed at: Fit and Scale scale it from this size. Ignored when ScaleMode is Fixed.

#### DesignHeight

```luau
Screen.DesignHeight: number
```

The height, in pixels, this Screen is designed at: Fit and Scale scale it from this size. Ignored when ScaleMode is Fixed.

#### DisplayOrder

```luau
Screen.DisplayOrder: number
```

Where this Screen is drawn among the others: higher is drawn over lower and takes the pointer first, and equal ones keep their order in the tree.

#### ScreenInsets

```luau
Screen.ScreenInsets: string
```

"None" lays it out over the whole screen. "DeviceSafeInsets" keeps it inside the device's safe area, clear of a phone's notch and home bar; a desktop screen has none, so it's the whole screen there.

