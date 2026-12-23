# Axcenity's own names

Paul asked on 2026-12-01 for every likeness to Roblox Studio to leave the editor: its names, its product words and the references to it, with names of Axcenity's own that are still memorable and approachable. He chose to rename the script API too, keeping every old name as a deprecated alias so existing projects, scripts and guides keep working ([ADR-0055](../../wiki/Architecture/Architecture-Decisions/ADR-0055-Axcenity-Names-With-Old-Names-As-Aliases.md)).

## What was found (main at `b995a30`)

- "Roblox" appeared 677 times, nearly all in code comments, docs and the wiki. Three places showed it to users: the Humanoid insert tooltip, the Humanoid API page and the Learn scripting guide.
- The larger likeness is naming: the script API's globals, services, value types and classes, and editor words such as Baseplate, studs, Toolbox and the Home, Model, Test and Plugins ribbon tabs.

## Editor and UI wording

| Now | New |
|---|---|
| Ribbon tabs Home, Model, World, UI, Script, Test, Plugins | Create, Shape, World, Interface, Code, Playtest, Add-ons (Shape became Build and Animate was added on 2026-12-23, ease-of-use M3) |
| Toolbox panel | Depot |
| studs (the world unit) | units (still 0.35 m each) |
| Baseplate (the floor in new projects) | Ground |
| Solid Modeling (ribbon group) | Combine |
| Developer Console (in-game) | Game Console |

Kept: Explorer, Properties, Output and Console (VS Code, Visual Studio and others use the same words), and the Model, Character, Terrain and Tree Studio tools ("studio" is a common word, and these tools are Axcenity's own).

## Script API and class names

| Now (stays as a deprecated alias) | New |
|---|---|
| `workspace`, Workspace | `world`, World |
| DataModel | Game (`game` stays) |
| ReplicatedStorage, ReplicatedFirst | SharedStorage, LoadFirst |
| ServerScriptService | ServerScripts |
| StarterPlayer, StarterPlayerScripts | PlayerSetup, PlayerScripts |
| LocalScript | ClientScript |
| RemoteEvent, RemoteFunction | NetworkEvent, NetworkFunction |
| BindableEvent, BindableFunction | ScriptEvent, ScriptFunction |
| CFrame | Transform |
| Color3 | Color |
| UDim, UDim2 | Span, Span2 |
| CFrameValue, Color3Value | TransformValue, ColorValue |
| `CFrame`, `WorldCFrame` (properties of parts, cameras, attachments, AlignOrientation) | `Transform`, `WorldTransform` |
| Spline `GetCFrameAt` | `GetTransformAt` |
| Decal and ProjectedDecal `Color3` | `Color` |
| ScreenGui, BillboardGui | Screen, Billboard |
| Frame, TextLabel, TextButton, ImageLabel, TextBox, ScrollingFrame | Panel, Label, Button, Image, TextInput, ScrollPanel |
| `BackgroundColor3`, `TextColor3` | `BackgroundColor`, `TextColor` |
| Humanoid, HumanoidDescription | Avatar, AvatarLook |
| SpawnLocation | SpawnPoint |
| UnionOperation, NegateOperation | UnionPart, CutterPart |
| `RunService.Heartbeat`, `Stepped`, `RenderStepped`, `IsStudio` | `Update`, `BeforePhysics`, `BeforeRender`, `IsEditor` |
| UserInputService, ContextActionService, CollectionService, Debris, TextChatService | InputService, ActionService, TagService, Cleanup, ChatService |
| ProximityPrompt, ClickDetector | InteractPrompt, Clickable |
| `leaderstats` folder | `scoreboard` |
| `CreateHumanoidModelFromDescription` | `CreateAvatarFromLook` |
| `StudsOffset`, `StudsPerTileU`, `StudsPerTileV` | `UnitsOffset`, `UnitsPerTileU`, `UnitsPerTileV` |

A child named after its class is found by either name: `character.Humanoid` and `WaitForChild("Humanoid")` find a new character's Avatar, and engine code looking for "Avatar" finds one saved as "Humanoid". Left for later: the `HumanoidRootPart` part name, `Enum.HumanoidStateType`, and the abstract classes `GuiObject`, `GuiBase2d`, `GuiButton`, `LayerCollector`, `PVInstance` and `PartOperation`.

Kept, because they are plain words most engines use and renaming them would touch nearly every script for little gain: Part, MeshPart, Model, Folder, Instance, Vector3, Enum, `GetService`, `Touched`, `task`, TweenService, Players and Lighting.

## Migration

1. **Aliases.** Each old name keeps working: `Instance.new("ScreenGui")`, `game:GetService("ReplicatedStorage")`, `workspace` and `CFrame.new` resolve to the new names. The definitions mark them `@deprecated`, so autocomplete shows the new name. Only what a script reads back gives the new name: `ClassName`, `typeof` and messages, so a check such as `typeof(x) == "CFrame"` needs the new name.
2. **Project upgrade.** World, level and prefab files, save slots, replays and version snapshots read old class, member and value type names through the aliases, so no format upgrade is needed; the next save writes the names now. **Edit ▸ Update Scripts…** rewrites old names in the project's Lua and block scripts (`core::renames::update_lua`, `project::plan_script_update_of`, `app/update_scripts.rs`). It changes a name only where the code shows what it means:
   - globals (`workspace`, `CFrame`, `Color3`, `UDim2`), unless the script declares the old or new name itself, which it lists as kept;
   - class and value type names in type annotations;
   - members (`.CFrame`, `.BackgroundColor3`), `RunService` events reached from `RunService`, and services reached from `game`;
   - the string passed to `GetService`, `Instance.new`, `IsA`, the `…OfClass` and `…WhichIsA` lookups, `GetPropertyChangedSignal`, and `.ClassName ==` or `typeof(…) ==` comparisons;
   - the children the engine made with old names (`Humanoid`, a `leaderstats` folder) in `FindFirstChild`, `WaitForChild` and member access.

   In block scripts it changes block code, Luau type fields, `class`, `property`, `method` and `event` fields, and object paths. Comments and other text stay as they are. It asks first, listing each script's renames, and is one undo step.
3. **Content.** Samples, templates, Blocks, the API reference, the Learn guides and the wiki move to the new names in the same stack of pull requests.
4. The aliases stay until Paul decides to drop them.

## Left as they are

- Research, audit and benchmark documents that compare Axcenity with Roblox Studio, Unity, Godot and others name Roblox as a fact about a competitor; they are not likenesses.
- luau-lsp's `roblox` platform mode is the tool's own name for the mode the editor's checker uses (`crates/editor/src/luau_check.rs`); it is not shown in the editor.
- Accepted ADRs keep their wording; ADR-0055 records the change.
- The `Team Create` folder name in `crates/collab/src/hosted.rs` is only read to move an old folder to `Collaborate`.

## Pull requests, in merge order

1. Reword Roblox mentions in code comments, docs and tooltips; this file and ADR-0055.
2. Editor wording (tabs, Depot, units, Ground, Combine, Game Console).
3. The alias and project-upgrade machinery.
4. One pull request per API group: services and globals, value types, UI classes, character and gameplay, networking and events.
5. Samples, templates, Blocks, docs and guides, and the wiki changelog.
