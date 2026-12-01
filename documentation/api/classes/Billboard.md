---
description: "UI that floats in the world, parented to a Part or MeshPart and drawn on the screen UI overlay."
---

# Billboard

```luau
Instance.new("Billboard")
```

UI that floats in the world, parented to a Part or MeshPart and drawn on the screen UI overlay. Size is on-screen; StudsOffset moves it in world units.

It also has every member of [Instance](Instance.md).

### Properties

#### Class

```luau
Billboard.Class: string
```

Space-separated CSS class names used to style descendants of this billboard.

#### Id

```luau
Billboard.Id: string
```

The CSS identifier used to style this billboard.

#### Theme

```luau
Billboard.Theme: string
```

The UI kit theme it and everything inside it are drawn in: a built-in preset (Axcenity, Daylight, Midnight, Ember, Forest, Ocean, Candy, Arcade, Parchment, Terminal, Frost, Royal) or the name of a project's own `.theme-name` rule (`"Night Sky"` is `.theme-night-sky`). Inside it, the kit's component classes (`btn primary`, `card`, `progress`…) style elements. Empty uses the theme of the nearest ancestor that has one, and with none the kit doesn't apply. Set it from a script to switch the look at once.

#### Enabled

```luau
Billboard.Enabled: boolean
```

If false, this billboard is not drawn.

#### Size

```luau
Billboard.Size: Span2
```

The on-screen size, in scale of the viewport plus a pixel offset.

#### StudsOffset

```luau
Billboard.StudsOffset: Vector3
```

World units added to the parent part's position. The offset is not rotated with the part.

#### MaxDistance

```luau
Billboard.MaxDistance: number
```

The billboard hides past this many units from the camera. 0 shows it at any distance.

