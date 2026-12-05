---
description: "The service that holds the SoundGroups, the game's audio buses."
---

# SoundService

```luau
game.SoundService
```

The service that holds the SoundGroups, the game's audio buses. Its groups' volumes are saved with the world in save slots. When a group is UserAdjustable, the game has an AudioSettings Screen in the World (made when it starts, hidden until a script sets its Enabled) with a slider for UserGameSettings.MasterVolume and one for each of those groups.

It also has every member of [Instance](Instance.md).

### Properties

#### Occlusion

```luau
SoundService.Occlusion: boolean
```

If true (the default), solid parts between a spatial sound and the camera muffle it: each wall, up to three, halves it and takes off more of the highs.

#### Footsteps

```luau
SoundService.Footsteps: boolean
```

If true (the default), characters' feet make footstep sounds as they land: by what they step on (the part's Material, MaterialVariant or a FootstepSurface attribute, or the Terrain layer) and the weather there, so the same path sounds dry, wet and squelchy in rain, or crunchy in snow. A Folder named Footsteps in SoundService with Sounds named after a set (Concrete, Wood, Metal, Grass, Dirt, Gravel, Sand, Snow, Fabric, Wet, Splash, Mud) replaces that set's built-in recordings; a SoundGroup named Footsteps in SoundService is what they play through. A character with the attribute Footsteps false is silent.

#### FootstepVolume

```luau
SoundService.FootstepVolume: number
```

How loud footsteps are (a multiplier like Sound.Volume, 1 by default). A character's FootstepVolume attribute multiplies it again.

