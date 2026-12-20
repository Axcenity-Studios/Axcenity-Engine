---
description: "The player's game UI settings, from game:GetService(\"GuiService\"), for a settings menu."
---

# GuiService

The player's game UI settings, from `game:GetService("GuiService")`, for a settings menu. They change every HUD and menu (and the UI Designer's artboard) and never the 3D world, and they're separate from the editor's own appearance. Both sides share them, and save slots keep them (as the settings `UI/TextScale`, `UI/HighContrast` and `UI/ReducedMotion`).

### Properties

#### TextScale

```luau
GuiService.TextScale: number
```

How much bigger UI text is drawn than it's authored, from 0.5 to 3; 1 is as authored. Text with TextScaled on still fits its box. Anything else is an error and changes nothing.

#### HighContrast

```luau
GuiService.HighContrast: boolean
```

If true, UI text is drawn black or white (whichever is nearer its colour) and see-through backgrounds are drawn solid.

#### ReducedMotion

```luau
GuiService.ReducedMotion: boolean
```

If true, UI motion that's only for looks happens at once: CSS transitions, tweens of UI elements, and the Animations and AnimationTracks playing on them jump to where they end (a looping one holds its first frame). Events such as Completed and Stopped still fire.

#### CutsceneIsPlaying

```luau
GuiService.CutsceneIsPlaying: boolean
```

Read only. True while a Sequence with LockPlayerInput plays or is paused (a cutscene): the engine draws none of its overlays but the dialogue box (no InteractPrompts, hotbar, quest tracker, chat or leaderboard), so a game's own HUD can hide too, as the templates' GameMenu hides its menu button. Both sides.

#### MenuIsOpen

```luau
GuiService.MenuIsOpen: boolean
```

Set by a game menu's ClientScript while it's open (the templates' GameMenu does): the cursor is free and shown, the character stands still, InteractPrompts, the hotbar, chat and leaderboard hide, and input reaches the game's scripts with gameProcessedEvent true. This device only; ClientScripts only. ClientScripts only.

### Functions

#### LeaveGame

```luau
GuiService:LeaveGame(): ()
```

Ends the game on this device, as a menu's Leave or Quit button does: the player closes (a joined player leaves the server), and the editor stops Play. ClientScripts only. ClientScripts only.

