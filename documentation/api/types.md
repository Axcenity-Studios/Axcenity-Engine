---
description: "Values that aren't Instances, such as Vector3, Transform and Signal."
---

# Data types

Values that aren't Instances, such as Vector3, Transform and Signal.

| Name | What it is |
|---|---|
| [Vector3](types/Vector3.md) | A position, size or direction in units. |
| [Vector2](types/Vector2.md) | A point or size on the screen, in pixels, such as a ScrollPanel's CanvasPosition. |
| [Color](types/Color.md) | A color, with each channel from 0 to 1. |
| [Transform](types/Transform.md) | A position and a rotation together. |
| [Random](types/Random.md) | A random number generator from `Random.new(seed)`. |
| [NumberSequence](types/NumberSequence.md) | A number that changes over time from 0 to 1, such as a particle's size over its life: keypoints in time order, with straight lines between them. |
| [NumberSequenceKeypoint](types/NumberSequenceKeypoint.md) | One point of a NumberSequence. |
| [ColorSequence](types/ColorSequence.md) | A color that changes over time from 0 to 1, such as a particle's color over its life. |
| [ColorSequenceKeypoint](types/ColorSequenceKeypoint.md) | One point of a ColorSequence. |
| [PhysicalProperties](types/PhysicalProperties.md) | How a part weighs, grips and bounces. |
| [Span](types/Span.md) | One UI axis as a scale and pixel offset. |
| [Span2](types/Span2.md) | A UI position or size with scale and pixel-offset components. |
| [EnumItem](types/EnumItem.md) | One choice of an enum, such as `Enum.Material.Neon`. |
| [InputService](types/InputService.md) | The player's keyboard, mouse, touch screen and game controllers, and the input map's actions, from `game:GetService("InputService")`. |
| [ActionService](types/ActionService.md) | Functions bound to inputs, from `game:GetService("ActionService")`. |
| [RunService](types/RunService.md) | The game's frame loop, from `game:GetService("RunService")`. |
| [Cleanup](types/Cleanup.md) | Destroys Instances later without waiting, from `game:GetService("Cleanup")`. |
| [HttpService](types/HttpService.md) | JSON and GUIDs, from `game:GetService("HttpService")`, on both sides; and in Scripts on a dedicated server, HTTP requests to the hosts the game's allowlist names (`multiplayer.http_allow` in `axcenity.json`, or Settings > This project > Multiplayer and Steam). |
| [PhysicsService](types/PhysicsService.md) | Collision groups, from `game:GetService("PhysicsService")`. |
| [RaycastParams](types/RaycastParams.md) | Which parts `world:Raycast`, `Spherecast`, `Blockcast` and `Shapecast` find, from `RaycastParams.new()`. |
| [OverlapParams](types/OverlapParams.md) | Which parts `world:GetPartBoundsInBox`, `GetPartBoundsInRadius` and `GetPartsInPart` list, from `OverlapParams.new()`. |
| [ContentProvider](types/ContentProvider.md) | Loads files ahead of time, so they don't load the moment they're first needed, from `game:GetService("ContentProvider")`. |
| [DataService](types/DataService.md) | The project's data tables (`assets/data/*.data.json`, made in the Data Table tab), from `game:GetService("DataService")`. |
| [HubService](types/HubService.md) | A game's servers talking to each other, from `game:GetService("HubService")` (Scripts only): messages on topics, and presence, values every server sees (such as which server a player is on). |
| [SortedMap](types/SortedMap.md) | Keys and values in the hub's memory, from `HubService:GetSortedMap`, that every server of the game shares. |
| [Queue](types/Queue.md) | Items in the hub's memory handed out in order (higher priority first, then oldest), from `HubService:GetQueue`, that every server of the game shares. |
| [DatabaseService](types/DatabaseService.md) | A game's lasting data, shared by every server of the game, from `game:GetService("DatabaseService")` (Scripts only). |
| [TravelService](types/TravelService.md) | Sends players to another room of a multi-room server or to another server, from `game:GetService("TravelService")` in a Script (a ClientScript gets an error: a device never moves itself; on a server with rooms, a device that asks to change room by itself is refused unless the server runs with `--players-change-rooms`). |
| [Store](types/Store.md) | Keys and values that last, from `DatabaseService:GetStore`. |
| [Ranking](types/Ranking.md) | A number for each key, read back in order, from `DatabaseService:GetRanking`: leaderboards and high scores. |
| [DialogueService](types/DialogueService.md) | Dialogues (`assets/dialogue/*.dialogue.json`, made in the Dialogue tab), from `game:GetService("DialogueService")`. |
| [QuestService](types/QuestService.md) | Quests, from `game:GetService("QuestService")`: rows of the data table `quests` (Title, Description), with objectives from `quest_objectives` (Quest, Kind: Count, Reach or Talk, Target, Count, Text). |
| [GameplayService](types/GameplayService.md) | The gameplay framework's shared calls (feature expansion AE-01.1), from `game:GetService("GameplayService")`. |
| [FactionService](types/FactionService.md) | Factions and how they regard each other (feature expansion AE-01.1), from `game:GetService("FactionService")`. |
| [ItemService](types/ItemService.md) | Items as records (feature expansion AE-01.2), from `game:GetService("ItemService")`. |
| [PathService](types/PathService.md) | Paths across the game's navigation mesh, the one NavigationAgents and Humanoids' `MoveTo` walk on, from `game:GetService("PathService")`: plan a patrol, check that a target can be reached, or move an NPC of your own. |
| [FirearmService](types/FirearmService.md) | Firearm physics for scripts, from `game:GetService("FirearmService")`: a shot's push (bullet and powder gas momentum), how the gun and hands move after it (slide cycle, muzzle flip, kick), the bullet's flight with drag and real gravity, and layered gunshots that are heard after the sound has travelled and dulled by the air. |
| [Recoil](types/Recoil.md) | A gun's recoil as it plays out, from `FirearmService:CreateRecoil(spec)`: the engine's simulation of one shot (the slide's cycle, the hands as damped springs), added up over every shot still moving the gun, so quick shots climb. |
| [Path](types/Path.md) | A walk across the navigation mesh, from `PathService:CreatePath()`. |
| [ConsoleService](types/ConsoleService.md) | The game's own commands for the Game Console (F9), from `game:GetService("ConsoleService")`. |
| [DataTable](types/DataTable.md) | A data table, read-only. |
| [DataRow](types/DataRow.md) | One row of a data table, read by column name: `row.Damage`. |
| [LoadFirst](types/LoadFirst.md) | What loads first on the player's side, from `game:GetService("LoadFirst")`. |
| [TweenService](types/TweenService.md) | Moves properties smoothly to goals over time, from `game:GetService("TweenService")`. |
| [TagService](types/TagService.md) | Tags on Instances, from `game:GetService("TagService")`. |
| [SaveService](types/SaveService.md) | Save slots, player data, settings and checkpoints, from `game:GetService("SaveService")`. |
| [LevelService](types/LevelService.md) | The game's levels, from `game:GetService("LevelService")`: `world.json` is the start level, and each other level is `levels/<name>.world.json`. |
| [NetworkService](types/NetworkService.md) | Hosting and joining games, from `game:GetService("NetworkService")`, so a menu can do them. |
| [ReplayService](types/ReplayService.md) | Recording the game to a `.replay` file, and keeping the last few seconds for a kill cam, from `game:GetService("ReplayService")`. |
| [ShieldService](types/ShieldService.md) | The game's side of Axcenity Shield, its multiplayer protection, from `game:GetService("ShieldService")` in a Script (a ClientScript gets an error: a player's device is never trusted with it). |
| [LocalizationService](types/LocalizationService.md) | The language UI text shows, from `game:GetService("LocalizationService")`. |
| [GuiService](types/GuiService.md) | The player's game UI settings, from `game:GetService("GuiService")`, for a settings menu. |
| [XRService](types/XRService.md) | A game played in a VR headset, from `game:GetService("XRService")`. |
| [UserGameSettings](types/UserGameSettings.md) | This computer's graphics settings, from `game:GetService("UserGameSettings")`, for a settings menu. |
| [Tween](types/Tween.md) | Properties moving to goals, made by `TweenService:Create`. |
| [ProgressTracker](types/ProgressTracker.md) | Work being done, counted out of a total or as named steps, from a ProgressBar's `Track` or `Watch`. |
| [TweenInfo](types/TweenInfo.md) | How a tween plays, from `TweenInfo.new`. |
| [InputObject](types/InputObject.md) | One input, as `InputService`'s events and `ActionService`'s actions get it. |
| [RaycastResult](types/RaycastResult.md) | Where `world:Raycast` (or a shape cast) first met a collider, or nil when it missed. |
| [Ray](types/Ray.md) | A half-line from `Origin` along `Direction`, from `Camera:ScreenPointToRay`. |
| [Mouse](types/Mouse.md) | The mouse in the world, from `Players.LocalPlayer:GetMouse()`. |
| [Signal](types/Signal.md) | An event, such as `part.Touched`. |
| [Connection](types/Connection.md) | A function connected to an event, returned by `Connect`. |
