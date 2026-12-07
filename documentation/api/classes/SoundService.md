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

If true (the default), anchored solid parts and Terrain between a spatial sound and the camera muffle it, each by its Material and thickness: a thin glass pane or cloth a little, a brick or concrete wall as much as one and a half plain walls, a thick one more (up to three walls' worth). Each wall's worth halves it and takes off more of the highs.

#### AutoReverb

```luau
SoundService.AutoReverb: boolean
```

If true (the default), the room round the camera is heard: rays out from it find how closed in, how big and how hard (by Material: stone and concrete ring, wood less, fabric and sand soak it up) it is, and every spatial sound takes that reverb, fading over 0.4 seconds as the camera moves from room to room. Out in the open there's none. A ReverbZone the camera is in always wins.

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

#### WeatherSounds

```luau
SoundService.WeatherSounds: boolean
```

If true (the default), the weather is heard with no Sounds placed: rain as hard as it falls (a hiss, single drops and a roar in a downpour), a faint hush of falling snow, wind by Workspace.GlobalWind (gusting, with a whistle in a gale) and thunder after each lightning flash, a crack first when it's near. Indoors it's quieter and duller and comes from the openings, as a Sound with Outdoors does. A SoundGroup named Weather in SoundService is what it plays through.

#### WeatherVolume

```luau
SoundService.WeatherVolume: number
```

How loud all the weather's sounds are (a multiplier like Sound.Volume, 1 by default, up to 4).

#### RainVolume

```luau
SoundService.RainVolume: number
```

How loud the rain is (a multiplier, 1 by default, up to 4), times WeatherVolume.

#### SnowVolume

```luau
SoundService.SnowVolume: number
```

How loud falling snow is (a multiplier, 1 by default, up to 4), times WeatherVolume.

#### WindVolume

```luau
SoundService.WindVolume: number
```

How loud the wind is (a multiplier, 1 by default, up to 4), times WeatherVolume.

#### ThunderVolume

```luau
SoundService.ThunderVolume: number
```

How loud thunder is (a multiplier, 1 by default, up to 4), times WeatherVolume.

