---
description: "Inside a Screen: makes it the game's title screen."
---

# TitleScreen

```luau
Instance.new("TitleScreen")
```

Inside a Screen: makes it the game's title screen. As the game starts each player sees it, with Title, Subtitle and a Start button (ButtonText), and with HoldPlayer they can't move and nothing hurts them until they press Start: a click or a tap on the button, Enter, or a controller's A or Start. Then it hides on their device and Started fires on the server with that Player. Scripts call Show and Hide on the player's device.

It also has every member of [Instance](Instance.md).

### Properties

#### Title

```luau
TitleScreen.Title: string
```

The game's name, shown big in the middle (the Screen's Label named Title).

#### Subtitle

```luau
TitleScreen.Subtitle: string
```

A line under the title (the Label named Subtitle); empty shows none.

#### ButtonText

```luau
TitleScreen.ButtonText: string
```

The words on its Start button (the Button named Start).

#### HoldPlayer

```luau
TitleScreen.HoldPlayer: boolean
```

On: until the player presses Start, their character can't move and nothing hurts it (the server keeps its Health Invulnerable).

#### IsShowing

```luau
TitleScreen.IsShowing: boolean
```

Read-only: whether this device's player still sees it. Call Show or Hide to change it.

### Events

#### Started

```luau
TitleScreen.Started: Signal
```

Fires on the server with the Player who pressed Start, once they can move (and be hurt).

### Functions

#### Show

```luau
TitleScreen:Show(): ()
```

LocalScripts: shows it again to this device's player (with HoldPlayer, holding them still until they press Start again).

#### Hide

```luau
TitleScreen:Hide(): ()
```

LocalScripts: hides it, as pressing Start does (Started fires on the server).

