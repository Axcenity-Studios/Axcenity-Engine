---
description: "The player's game UI settings, from game:GetService(\"GuiService\"), for a settings menu."
---

# GuiService

The player's game UI settings, from `game:GetService("GuiService")`, for a settings menu. They change every HUD and menu (and the UI Designer's artboard) and never the 3D world, and they're separate from the editor's own appearance. Both sides share them, and save slots keep them (as the settings `UI/TextScale`, `UI/HighContrast`, `UI/ReducedMotion`, `UI/Captions` and `UI/CaptionSounds`).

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

If true, UI text is drawn black or white (whichever is nearer its color) and see-through backgrounds are drawn solid.

#### ReducedMotion

```luau
GuiService.ReducedMotion: boolean
```

If true, UI motion that's only for looks happens at once: CSS transitions, tweens of UI elements, and the Animations and AnimationTracks playing on them jump to where they end (a looping one holds its first frame). Events such as Completed and Stopped still fire.

#### Captions

```luau
GuiService.Captions: boolean
```

True (the default) shows the words of speech and announcements this player hears at the bottom of the screen: a playing Sound's Caption (CaptionKind Speech) and the text of a line played with PlayLipSync and its Sound. At most two show at once, the nearest first, each long enough to read. False shows none.

#### CaptionSounds

```luau
GuiService.CaptionSounds: boolean
```

If true (false by default), sound effects' captions show too: a Sound's Caption with CaptionKind SoundEffect, such as "[door creaks]". Nothing shows while Captions is false.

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

#### TouchControlsEnabled

```luau
GuiService.TouchControlsEnabled: boolean
```

True (the default) shows the engine's touch controls on a touch screen: a movement stick, Jump, Crouch, Run, Use while a prompt shows, and Fire, Aim and Drop while a Tool is in hand, with the rest of the screen turning the camera. Set it to false in a game that draws its own. A game changes the defaults in its `touch_controls.json`. ClientScripts only. ClientScripts only.

### Functions

#### LeaveGame

```luau
GuiService:LeaveGame(): ()
```

Ends the game on this device, as a menu's Leave or Quit button does: the player closes (a joined player leaves the server), and the editor stops Play. ClientScripts only. ClientScripts only.

#### EditTouchControls

```luau
GuiService:EditTouchControls(): ()
```

Opens the touch controls' edit mode, as the game menu's Controls page does on a touch screen: the player drags controls where they want them, pinches or sizes them, hides the ones they don't use and sets how see-through they are, then taps Done. What they choose is kept on their device for this game. ClientScripts only. ClientScripts only.

