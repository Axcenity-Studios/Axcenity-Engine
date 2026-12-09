---
description: "The root of the game, called game in scripts."
---

# Game

```luau
game
```

The root of the game, called `game` in scripts.

It also has every member of [Instance](Instance.md).

### Properties

#### World

```luau
Game.World: World
```

The service that holds the 3D world. Parts inside it are drawn.

#### Players

```luau
Game.Players: Players
```

The service with a Player for everyone in the game.

#### Lighting

```luau
Game.Lighting: Lighting
```

The service for the world's lighting. It sets sun shadows, the sky colors that metal parts reflect, and post-processing (exposure, tone mapping and bloom).

#### SharedStorage

```luau
Game.SharedStorage: SharedStorage
```

The service for things Scripts and ClientScripts share, such as NetworkEvents and ModuleScripts.

#### ServerScripts

```luau
Game.ServerScripts: ServerScripts
```

The service that holds server scripts (`scripts/*.server.lua`). Players' devices never get what's inside.

#### ServerStorage

```luau
Game.ServerStorage: ServerStorage
```

The service for things only the server uses, such as Models a Script clones into the World. It's saved with the world, and players' devices never get what's inside: to them it's empty.

#### PlayerSetup

```luau
Game.PlayerSetup: PlayerSetup
```

The service with what each player starts with: PlayerScripts, and the StarterCharacter each character is a copy of.

#### Teams

```luau
Game.Teams: Teams
```

The service that holds the Teams players can be on.

#### SoundService

```luau
Game.SoundService: SoundService
```

The service that holds the SoundGroups, the game's audio buses. Its groups' volumes are saved with the world in save slots. When a group is UserAdjustable, the game has an AudioSettings Screen in the World (made when it starts, hidden until a script sets its Enabled) with a slider for UserGameSettings.MasterVolume and one for each of those groups.

#### ChatService

```luau
Game.ChatService: ChatService
```

The default chat (Phase 67): a chat window at the bottom left that `/` opens, styled with `ChatService` rules (`ChatService::key` styles the names). SendMessage sends from a ClientScript; on the server, OnIncomingMessage sees every message and returns its text, changed or not, or nil to drop it; DisplaySystemMessage shows a message from the game. MessageReceived fires on each device as a message arrives. ChatEnabled off hides the window.

#### DataLayerService

```luau
Game.DataLayerService: DataLayerService
```

The service that holds the project's DataLayers (roadmap R16). Every level shares them. In a game, a switched-off layer's Instances are set aside inside the layer: not simulated, drawn or sent to players. SetLayerActive (Scripts only) switches a layer, IsLayerActive reads it and LayerChanged reports it on every device. A loaded level's own members of a switched-off layer are set aside too, and save slots keep each layer's state.

#### Cleanup

```luau
Game.Cleanup: Cleanup
```

Destroys Instances later (same as `game:GetService("Cleanup")`).

#### HttpService

```luau
Game.HttpService: HttpService
```

JSON and GUIDs (same as `game:GetService("HttpService")`).

#### ContentProvider

```luau
Game.ContentProvider: ContentProvider
```

Loads files ahead of time (same as `game:GetService("ContentProvider")`).

#### DataService

```luau
Game.DataService: DataService
```

The project's data tables (same as `game:GetService("DataService")`).

#### InputService

```luau
Game.InputService: InputService
```

The player's keyboard, mouse and controllers (same as `game:GetService("InputService")`). ClientScripts only.

#### ActionService

```luau
Game.ActionService: ActionService
```

Functions bound to inputs by priority (same as `game:GetService("ActionService")`). ClientScripts only.

#### RunService

```luau
Game.RunService: RunService
```

The game's frame loop, with `BeforePhysics`, `Update` and `BeforeRender` (same as `game:GetService("RunService")`).

#### TweenService

```luau
Game.TweenService: TweenService
```

Moves properties smoothly to goals (same as `game:GetService("TweenService")`).

#### TagService

```luau
Game.TagService: TagService
```

Tags on Instances (same as `game:GetService("TagService")`).

#### SaveService

```luau
Game.SaveService: SaveService
```

Save slots, player data, settings and checkpoints (same as `game:GetService("SaveService")`).

#### LevelService

```luau
Game.LevelService: LevelService
```

The game's levels (same as `game:GetService("LevelService")`).

#### PhysicsService

```luau
Game.PhysicsService: PhysicsService
```

Collision groups (same as `game:GetService("PhysicsService")`).

#### ConsoleService

```luau
Game.ConsoleService: ConsoleService
```

The game's Game Console commands (same as `game:GetService("ConsoleService")`).

#### NetworkService

```luau
Game.NetworkService: NetworkService
```

Hosting and joining games (same as `game:GetService("NetworkService")`).

#### ReplayService

```luau
Game.ReplayService: ReplayService
```

Replays and kill cams (same as `game:GetService("ReplayService")`).

#### ShieldService

```luau
Game.ShieldService: ShieldService
```

The game's side of Axcenity Shield, in Scripts only (same as `game:GetService("ShieldService")`). Scripts only.

#### LocalizationService

```luau
Game.LocalizationService: LocalizationService
```

The language UI text shows (same as `game:GetService("LocalizationService")`).

#### GuiService

```luau
Game.GuiService: GuiService
```

The player's game UI settings (same as `game:GetService("GuiService")`).

#### UserGameSettings

```luau
Game.UserGameSettings: UserGameSettings
```

This computer's graphics settings (same as `game:GetService("UserGameSettings")`). ClientScripts only.

#### XRService

```luau
Game.XRService: XRService
```

A game played in a VR headset: the player's head and hands, how they move, a controller's buzz (same as `game:GetService("XRService")`). ClientScripts only. ClientScripts only.

#### LoadFirst

```luau
Game.LoadFirst: LoadFirst
```

What loads first on the player's side, with `RemoveDefaultLoadingScreen` (same as `game:GetService("LoadFirst")`).

### Functions

#### GetService

```luau
Game:GetService(className: string): Instance
```

The service with this class name, such as `"Players"`, `"LoadFirst"`, `"RunService"`, `"SaveService"`, `"LevelService"`, `"NetworkService"`, `"ReplayService"`, `"ShieldService"` (Scripts only), `"LocalizationService"`, `"GuiService"`, `"Cleanup"`, `"HttpService"`, `"ContentProvider"`, `"DataService"`, `"DatabaseService"` (Scripts only), `"TravelService"` (Scripts only), `"HubService"` (Scripts only), `"DialogueService"`, `"QuestService"`, `"PathService"`, `"GameplayService"`, `"FactionService"`, `"ItemService"`, `"FirearmService"`, `"ConsoleService"`, `"PhysicsService"`, `"TweenService"`, `"TagService"`, `"UserGameSettings"`, `"XRService"`, `"InputService"` or `"ActionService"`.

```lua
local TweenService = game:GetService("TweenService")
local Players = game:GetService("Players")
```

#### FindService

```luau
Game:FindService(className: string): Instance?
```

Like GetService, but nil when there's no service with this name, instead of an error: `if game:FindService("QuestService") then ... end`.

