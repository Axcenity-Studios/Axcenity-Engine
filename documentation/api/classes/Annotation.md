---
description: "A review pin: a note at Position, about Adornee when it's set, with a Label drawn beside it, its Text, a Status (Open, InProgress, Resolved), a Color, free Metadata and who made it when."
---

# Annotation

```luau
Instance.new("Annotation")
```

A review pin: a note at Position, about Adornee when it's set, with a Label drawn beside it, its Text, a Status (Open, InProgress, Resolved), a Color, free Metadata and who made it when. The editor's Pin tool makes them in an Annotations folder in the Workspace. Saved with the world and shared in Collaborate like any Instance; shown only while editing, never in a game.

It also has every member of [Instance](Instance.md).

### Properties

#### Position

```luau
Annotation.Position: Vector3
```

Where the pin is, in the world, wherever the Annotation sits in the tree.

#### Orientation

```luau
Annotation.Orientation: Vector3
```

The pin's turn, for the editor's Move handles; it doesn't change how the pin looks.

#### Adornee

```luau
Annotation.Adornee: Instance?
```

What the note is about, if anything: selecting the pin's object in the editor shows it.

#### Label

```luau
Annotation.Label: string
```

A short title drawn beside the pin in the Scene View.

#### Text

```luau
Annotation.Text: string
```

The note itself.

#### Status

```luau
Annotation.Status: EnumAnnotationStatus | "Open" | "InProgress" | "Resolved"
```

Where the review stands: Open, InProgress or Resolved. A resolved pin is drawn faded.

#### Color

```luau
Annotation.Color: Color
```

The pin's colour.

#### Metadata

```luau
Annotation.Metadata: string
```

Free text for tools and scripts, usually JSON, kept with the pin.

#### Author

```luau
Annotation.Author: string
```

Who made the pin.

#### Created

```luau
Annotation.Created: string
```

When the pin was made, as YYYY-MM-DDTHH:MM:SSZ in UTC.

#### Locked

```luau
Annotation.Locked: boolean
```

If true, the editor's viewport can't select or change it, and the building tools leave it alone. It has no effect in a running game.

