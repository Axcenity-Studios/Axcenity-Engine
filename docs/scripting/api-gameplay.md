# Gameplay framework

Feature expansion AE-01 ([design](../research/feature-expansion/ae-01-gameplay.md)): the shared pieces that abilities, quests, shops, recipes and AI build on. Code: `crates/gameplay/src/condition.rs` (conditions, no Lua in it), `gameplay_service.rs` (`GameplayService`), `gameplay_id.rs` (`FindById`) and `faction.rs` (factions and `FactionService`). Tags, including `HasTagUnder` and `GetTaggedUnder`, are in [api-core.md](api-core.md); stats (`GetStatBase`, `SetStatBase`, Effects as modifiers) in [api-abilities.md](api-abilities.md#stats). The example is `crates/samples/projects/gameplay-foundations`: a factions, an abilities and an effects table; Q smites the factions the hero's is hostile to, once a `Requires` condition (Level 2, no `Status` tag) holds; Rage, Blessing and Frost change Strength as a stat, by their stacking policies. Its game tests are in `tests/`.

## Conditions

One way to write "may this happen?", as JSON (a data table cell, a string property) or a Lua table:

```json
{ "all": [
  { "tag": "Status.Stunned", "not": true },
  { "attribute": "Mana", "atLeast": 20 },
  { "attribute": "Class", "equals": "Mage", "of": "other" }
] }
```

| Key | Means |
|---|---|
| `all`, `any` | A list of conditions: every one holds, or one of them does. An empty `any` never holds. |
| `not` | One condition that must not hold, or `"not": true` beside a leaf. |
| `tag` | The Model has the tag, or one under it (`Status` is true for `Status.Stunned`). |
| `attribute` with `atLeast`, `atMost` or `equals` | Compares a number, string or boolean attribute. A missing number attribute counts as 0, as Effects count it; a missing one equals `false`. |
| `faction` | The Model is in that faction (see Factions below). |
| `relation` | `Friendly`, `Neutral` or `Hostile`: the Model's faction regards the other Model's faction that way, or the faction named by `toward` (`{ "relation": "Hostile", "toward": "Bandits" }`). |
| `of` | `"subject"` (the default) or `"other"`: whose tags, attributes and faction a leaf reads. For `relation`, `"other"` asks how the other regards the subject. |

Ability `Requires` is a condition too, checked on the ability's character, else its parent ([api-abilities.md](api-abilities.md)). Items, stats and quests add leaves in later subphases.

A data table's `condition` column holds conditions as text; the Data Table tab reads each as it's typed, and Asset Check lists any that can't be read ([../project/data-tables.md](../project/data-tables.md)). The format is `assets::condition` (parsing and describing), evaluated by `gameplay::condition`.

## GameplayService

`game:GetService("GameplayService")`, on both sides. A ClientScript reads what its device has replicated.

- `Check(condition, subject, other?)` returns `true`, or `false` and the first reason it fails in words: "its Mana is 5, below 20", "it has the tag Status.Stunned", "the other hasn't the tag Shop". `condition` is JSON text (parsed once and kept) or a table; `subject` and `other` are Instances, usually Models. A condition that can't be read is an error that names the bad part ("the attribute Mana needs `atLeast`, `atMost` or `equals`").
- `FindById(id)` is the Instance in the game whose `GameplayId` string attribute is `id`, or nil (`crates/gameplay/src/gameplay_id.rs`). Instance IDs change between runs, so game data that must name an Instance (a shop's keeper, a quest's chest) names its gameplay ID. Each runtime remembers where it last found each ID and checks it's still true, so finding one again is one look; only an ID it hasn't found walks the game. IDs should be unique; with two, which one is found isn't fixed. A non-string is an error.

```lua
local Gameplay = game:GetService("GameplayService")
local ok, why = Gameplay:Check({ attribute = "Mana", atLeast = 20 }, character)
if not ok then print(why) end
local keeper = Gameplay:FindById("shop.keeper")
```

## Factions

Who is friendly, neutral or hostile to whom, for team rules, AI targets and conditions.

- **The table.** The project's `factions` data table (`assets/data/factions.data.json`, [data-tables.md](../project/data-tables.md)) has a row per faction and a column per other faction. Each cell is `Friendly`, `Neutral` or `Hostile`: how the row's faction regards the column's, so the table can be one-sided. A missing row, column or empty cell is Neutral, and a faction is Friendly to itself. With no table, every pair is Neutral. A cell with any other word is an error that names it.
- **A Model's faction** is its `Faction` attribute, else its Player's Team's `Faction` property. A Player's is its Team's.
- **Changes while the game runs** win over the table. They're kept as JSON in the Teams service's `FactionRelations` attribute, so they replicate to players' devices like any attribute, and a saved world keeps them.

`game:GetService("FactionService")`, on both sides:

- `GetFaction(instance)`: its faction, or nil.
- `GetRelation(a, b)`: how `a` regards `b`, as `"Friendly"`, `"Neutral"` or `"Hostile"`. Each is a faction's name or an Instance; nil when an Instance is in no faction.
- `SetRelation(a, b, relation)`: Scripts only. From now on `a` regards `b` as `relation`; `b`'s view of `a` doesn't change, so call it twice for both. In a ClientScript it's an error that says to ask the server.

```lua
local Factions = game:GetService("FactionService")
if Factions:GetRelation(guard, intruder) == "Hostile" then
    -- attack
end
Factions:SetRelation("Town", "Bandits", "Neutral") -- a truce
```

## Items

Feature expansion AE-01.2 ([design](../research/feature-expansion/ae-01-items.md)). An item is a row of an `items` data table ([data-tables.md](../project/data-tables.md)), named `"table:key"` as `Tool.Item` names one: `MaxStack` (1), `Weight` (0), `Category` (a hierarchical tag) and `Durability` (0: none) are what the rules read. What a player or a chest holds isn't Instances but **records** (`core::items`): an `Id` that stays the same through moves, saves and loads, the `Item`, a `Count`, its `Durability` and its own `Attributes`. Records of one item with the same durability and attributes stack up to `MaxStack`.

An **ItemContainer** holds them: up to `Slots` records (20; 0: no limit), `MaxWeight` (0: no limit) and `Accepts`, a category it takes with those under it (empty: any). `Public` (off) says who sees them in multiplayer: off, only the player it's under (inside their Player or their character, such as `Players.Bob.Backpack`); on, every player, as a chest's. Nothing in ServerStorage or ServerScriptService reaches a device. Destroying it destroys its records.

`StartingItems` (`"weapons:sword, potions:heal*3"`, each `table:key` or `table:key*count`) is a container's contents when the game starts: the server gives them if it's empty then, after what a player kept comes back, and to a copy that comes into the Workspace or a Player later (a PlayerSetup Backpack, a chest a Script clones from ServerStorage), before any Script's first ItemService change. One emptied later isn't filled again; what can't be given is a warning in Output, and Asset Check lists a `StartingItems` or `Tool.Item` naming an item that isn't in a table ([data-tables.md](../project/data-tables.md)). A `SaveWithPlayer` container its player emptied keeps nothing, so it gets its StartingItems again when they rejoin. A player's items: put an ItemContainer (a `Backpack`) in PlayerSetup and each joining Player gets a copy before `PlayerAdded` fires. With `SaveWithPlayer` on, a container directly in a Player is kept with the player's data by UserId, as `SaveService:SetPlayerData` keeps values, and comes back, with new `Id`s, when they join again: before `PlayerAdded` for a PlayerSetup copy, else before ItemService first changes it ([../architecture/saves.md](../architecture/saves.md)). A game that drops a player's items when they die moves them in a `Died` handler (`MoveAll`). Save slots keep them with the world ([../architecture/saves.md](../architecture/saves.md)).

`game:GetService("ItemService")` (`crates/gameplay/src/item_service.rs`; the rules, with no Lua, are `items.rs` and `world_items.rs`). Each change is a transaction: it checks everything first, changes nothing when it fails, and returns `true`, or `false` and why ("Bag is full (20 slots)", "1 weapons:sword weigh 4, and Pack has room for 2 more", "Rack takes only Weapon items, and ores:iron is Material"). A wrong argument (a count of 0, a non-container) is an error. Changes are Scripts only; in a ClientScript they're errors that say to ask the server.

- `Give(container, item, count?, attributes?)`: tops up its stacks first, then makes records.
- `Take(container, itemOrId, count?)`: by item (1 by default, from the last stacks first) or by a record's `Id` (all of it by default).
- `Move(from, to, id, count?)`, `MoveAll(from, to)`: a whole record that doesn't stack onto another keeps its `Id`.
- `Split(container, id, count)`: returns the new record's `Id`, or nil and why. `Swap(container, slotA, slotB)` (from 1).
- `SetDurability(container, id, value)`, `SetItemAttribute(container, id, name, value)` (a boolean, number or string; nil removes).
- Both sides: `GetItems(container)` (records in slot order, each `{Id, Item, Count, Durability, Attributes}`), `GetItem(id)` (with its `Container`), `Count(container, item)`, `Weight(container)`, and `Changed(container)`, which fires on both sides after a change, once per container per round. A player's device reads what it has been sent and hears `Changed` as the server's changes arrive.
- `Drop(container, id, count?, position?)`: the record moves into a **world item**, a Model in the Workspace (named after the item) with a small anchored `Handle` part, a `Pickup` InteractPrompt and a Public ItemContainer named `WorldItem` holding it (`crates/gameplay/src/world_items.rs`). With no position it lands 3 studs ahead of the character of the Player the container is in. Returns the Model, or nil and why. `Pickup(worldItem, container)` moves it all back, all or nothing, and the Model goes. A player's `Pickup` prompt picks it up into the first ItemContainer directly in their Player that takes it (on their device, as a request to the server). Every device sees a world item's record, and slots save it with the world. A game styles its world items by finding the Models (or its own `Drop` handler code).
- **Equipment** (`crates/gameplay/src/equipment.rs`): an ItemContainer with `EquipmentSlots` (`"Head,Chest,MainHand,OffHand"`) holds one item per named slot, each an item whose `EquipSlot` column names that slot. Its holder is the Model it's in, or the character of the Player it's in. `Equip(from, equipment, id)` moves one of the record into its slot, moving what's there back to `from`, once the holder meets the item's `Requires` condition; `Unequip(equipment, slot, to)` moves it out; `GetEquipped(equipment, slot)` (both sides) reads it. `Move`, `Give` and `Pickup` into equipment keep to the slots but don't check `Requires`; a player's `RequestMove` can't put items into equipment at all, and `Pickup` by prompt skips it. While an item is equipped, each `Stat.<name>` column is an Add modifier on the holder's stat `<name>` ([stats](api-abilities.md#stats), the same as a lasting Effect's, so it comes off exactly), and an item with a Tool template (a Tool whose `Item` names it, in ReplicatedStorage or ServerStorage) is in the holder's hand: a copy in its Inventory with `CanBeDropped` off, so everything Tools do keeps working. The server keeps both following the records each round, so a respawned character wears them again. A Health's `Health` isn't a stat equipment changes; use `MaxHealth`.
- `OpenFor(player, container)` and `CloseFor(player, container)` (Scripts only): a container opened for a player reaches their device and they may use it with requests from anywhere, as their own, until it's closed or destroyed (a shop's stock, a bank, a trade window). Not for one in ServerStorage or ServerScriptService. `CloseFor` returns whether it was open.
- ClientScripts ask: `RequestMove(from, to, id, count?)`, `RequestSplit(container, id, count)`, `RequestSwap(container, slotA, slotB)`, `RequestDrop(container, id, count?)` (ahead of their character), `RequestPickup(worldItem)` (within 12 studs), `RequestEquip(from, equipment, id)` and `RequestUnequip(equipment, slot, to)` return whether they asked (`crates/gameplay/src/item_requests.rs`). The server checks that the player may use every container named (their own, one a Script opened for them, or a `Public` one whose part or Model is within 12 studs of their character), then runs the same transaction; whatever a modified device sends, it gets nothing a Script wouldn't give it. Each refusal fires `RequestRefused(player, why)` on the server, for the game to tell the player. In a Script these are errors that say to call `Move`, `Split` or `Swap`.
- **ItemGrid** (a UI element, [ui.md](../ui.md)): shows a container's records on the device it's drawn on, from that device's own records, so nothing is added to the tree or sent. It shows its `Container` when that's set (an ItemContainer, else nothing), otherwise the local player's container named `ContainerName` (`"Backpack"`; `crates/gameplay/src/item_grid.rs`, `bound_container`). Dragging an item from one grid onto another (or onto another cell of the same one) fires the target grid's `ItemDropped(id, fromGrid, cell)` on ClientScripts (`cell` from 1, nil between cells) and, while its `MovesItems` is on (the default), asks the server for what the drop means: onto an equipment container `RequestEquip`, off one `RequestUnequip`, within one plain container `RequestSwap` with the cell dropped on (nothing on an empty cell past the records or its own), and between containers `RequestMove` of the whole record (`drop_request`). The server checks it like any other request, so a grid can't move what the player may not. Turn `MovesItems` off to decide in the script instead.

```lua
local Items = game:GetService("ItemService")
local ok, why = Items:Give(player.Backpack, "potions:heal", 3)
if not ok then print(why) end
for _, item in Items:GetItems(player.Backpack) do
    print(item.Id, item.Item, item.Count)
end
```

ItemService keeps a ledger of what it gave and took (`ItemService::ledger` in Rust): the records held plus what destroyed containers took (`ItemStore::lost`) always equal given minus taken, which `items_tests.rs` checks over thousands of random operations. How records reach devices: [networking.md](../architecture/networking.md) ("Item records"). The example is `crates/samples/projects/items`: a `gear` and a `potions` items table, a hero's Backpack (8 slots, 20 weight) and Equipment (`Head, MainHand`) and a Public chest that start with their `StartingItems`; E at the chest takes everything, H drinks a potion (an ability that `Take`s one and heals by its `Heals` column) and G equips the gear, so the sword adds 5 Strength and is in hand from its Tool template, and the crown waits for Level 5. Its game tests cover stacking, splitting, a refused heavy give, equipment, dropping and picking up, and the chest's prompt. The UI's ItemGrids are above.

## Firearms

`game:GetService("FirearmService")`, on both sides (`crates/gameplay/src/firearm.rs` is the physics, with no Lua in it; `firearm_service.rs` the service). It works out how a gun moves when it fires, where its bullet goes and how its shot is heard, from the gun's own numbers, so a pistol, a magnum and a revolver each kick and sound like themselves without hand-tuned curves. It moves nothing by itself: a script reads the numbers and poses the gun, the arms and the camera.

**A gun** is a table (lengths in metres, masses in kilograms, forces in newtons):

| Key | Means |
|---|---|
| `Cartridge` | One of `GetCartridges()`: `9x19mm`, `.45 ACP`, `.50 AE`, `5.7x28mm`, `.357 Magnum`, `.38 Special`, `.380 ACP`, `.40 S&W`, `.44 Magnum`. Its bullet, powder, published velocity and test barrel, G1 ballistic coefficient and loudness. |
| `Mass` | The loaded gun. |
| `Barrel` | Barrel length; the velocity scales from the cartridge's test barrel by (length ratio)^0.15. `Velocity` sets it outright. |
| `BoreHeight` | Bore axis above the top of the shooter's grip: the lever the push flips the gun by. 0.02 by default. |
| `Action` | `Fixed` (revolver, the frame takes the push), `ShortRecoil` (slide and barrel recoil locked together, the barrel stops, the slide runs on), `Blowback`, `DelayedBlowback` (the slide alone), `Gas` (with `GasSlideShare`, the part of the push the slide takes). |
| `SlideMass`, `BarrelMass`, `SpringPreload`, `SpringFull`, `Travel`, `UnlockTravel` | The slide: its mass, the barrel's, the recoil spring's force at rest and fully back, how far it runs back and how far before the barrel unlocks. Defaults fit a service pistol. |
| `Hands` | `"Two"` (the default) or `"One"`: the shooter model the gun is held in. |

**Recoil.** The push is the bullet's momentum plus the powder gas leaving at 1.5 times the bullet's speed (SAAMI's handgun factor), given the gun as its action passes it on: a revolver's frame all at once; a pistol's slide (and barrel, until it unlocks) back against the spring while cocking the hammer, then home stripping the next round (back in about 6 ms, home in 25 to 35 ms for a service pistol), the slide striking the frame at the end of its travel and slamming home, the gun taking each blow as it lands. The shooter is a damped spring along the bore (the arms: 2.5 kg at 4 Hz two-handed, 1.4 kg at 3 Hz one-handed) and a turning spring about the wrists (the flip), stepped every 20 microseconds over 0.6 s. A service 9 mm flips about 7° two-handed and peaks after 0.04 to 0.1 s; one hand flips it more than 1.4 times as far; a .50 AE about 25°.

- `Simulate(gun)` returns a table: `Flip` and `FlipTime` (degrees, seconds to the peak), `Kick` and `KickTime` (metres back), `Dip` (degrees below the start as it settles), `SettleTime`, `UnlockTime`, `SlideBackTime`, `SlideHomeTime`, `SlideSpeed`, `PeakForce`, `Velocity`, `Energy`, `Impulse`, `FreeRecoilSpeed`, `FreeRecoilEnergy`, and `Pitch`, `Back` and `Slide` curves sampled every millisecond.
- `CreateRecoil(gun)` returns a **Recoil**, the response worked out once and replayed: `Fire(scale?)` adds a shot (shots in quick succession add up, as a fast string of shots climbs), `Step(dt)` advances it, `Reset()`. Read after each step: `Pitch`, `Yaw`, `Roll` (degrees; each shot's sideways turn and roll vary at random by 0.08 and 0.16 of its flip), `Back` and `Up` (units), `Slide` (units the slide is back), `CameraPitch` and `CameraYaw` (the part of it a first-person camera should take: 0.16 and 0.3), `Moving` and `Stats` (the `Simulate` table).
- `Cast(origin, direction, cartridge, params?)` flies a bullet from `origin` along `direction` (units) at the cartridge's velocity, with drag from its G1 coefficient and real gravity (9.81 m/s², not the Workspace's), in steps of 1/240 s, and returns the first `workspace:Raycast` hit with `Time`, `Speed` (units a second), `Energy` (joules), `Velocity` and `Travelled` added, or nil after 2 km. `cartridge` is a name or a gun table (its barrel sets the velocity). `params` are RaycastParams.
- `PlayShot(folder, position, own?)` plays a gunshot at `position` from a Folder of Sounds named by distance: `shot_fp` (the shooter's own, played alone when `own` is true, from `position`, so it is heard on the gun: to the right of a first-person view, beside the character in third person), `shot_near` (to 15 m), `shot_mid` (from 40 m), `shot_far` (from 160 m), crossfaded between, a missing layer standing in for its neighbour. Each shot varies ±3 % in speed and ±1.5 dB, and reads each Sound's `Volume`, `PlaybackSpeed`, roll-off distances and `SoundGroup`. As every one-shot played at a place, it reaches the camera after its distance at the speed of sound, duller the further it is ([api-sound.md](api-sound.md#footsteps)).
- `GetCartridge(name)` is the cartridge's numbers; `GetCartridges()` their names.

```lua
local Firearms = game:GetService("FirearmService")
local gun = { Cartridge = "9x19mm", Mass = 0.905, Barrel = 0.114, BoreHeight = 0.019,
	Action = "ShortRecoil", SlideMass = 0.31 }
local recoil = Firearms:CreateRecoil(gun)
-- on the trigger:
recoil:Fire()
Firearms:PlayShot(gunModel.Sounds, muzzle.WorldPosition, true)
local hit = Firearms:Cast(muzzle.WorldPosition, muzzle.WorldTransform.LookVector, gun, params)
-- every frame:
recoil:Step(dt)
grip.Transform = rest * Transform.Angles(math.rad(recoil.Pitch), math.rad(recoil.Yaw), 0) * Transform.new(0, 0, recoil.Back)
```

`cargo run -p axcenity-gameplay --example firearm_profile -- gun.json` prints a gun's numbers (ballistics, slide timing, both hands' curves at 120 Hz, downrange at 10, 25, 50 and 100 m) for an animator to key by. Tests: `crates/gameplay/src/firearm_tests.rs`.

## Mechanisms

Doors, drawers, lids, hatches, valves and shutters that open and close during Play (interactive props, 2026-12-23). Code: `crates/gameplay/src/mechanism.rs` (`MechanismSystem`); tests `mechanism_tests.rs`; sample `crates/samples/projects/mechanisms` (a door, a drawer, a locked hatch and its key, a shutter on a lever) with its game tests in `tests/`.

A `Mechanism` goes inside the part or Model that moves. It turns the parts around its `Pivot` Attachment's X axis (`Motion` Hinge) or slides them along it (Slide) by `OpenAmount` (degrees, or units) while `IsOpen`, over `OpenTime` seconds, eased in and out. With no Pivot, a Hinge turns like a door around the left edge (-X side) of its part, upright, and a Slide moves toward the front (LookVector). The parts' placed pose is `Openness` open: 0, closed, unless the editor left it open. Its parts should be Anchored.

- **Who moves it.** The server, in the system's `step`; a device following a server leaves the parts to replication, so every player sees the same door. A Pivot on a part the Mechanism doesn't move (a frame, or a part an outer Mechanism moves) is followed each step, so a drawer in a cabinet door swings with the door; one on its own moving part is fixed where it was at the start. **On a car:** when the Pivot is on a driven car's body (a VehicleSeat's car) and the Mechanism's part is alone in its own body (anchored and unwelded, as a wheel's part is), physics also places the part on the car after each step, at its `Openness`, so a door on a moving vehicle doesn't trail it by a frame (`physics` `vehicles.rs` `Rider`; test `vehicle_tests.rs`).
- **States.** `IsOpen` (target), `IsLocked` (plain `Locked` is the editor lock every Instance has), `NeedsPower` with `IsPowered` (no power: it stops where it is), `AutoCloseDelay` (seconds after it's fully open). `Openness` is read-only to scripts.
- **Players.** With `Interactive`, the first step makes an InteractPrompt named `MechanismPrompt` in its part (a Model's PrimaryPart, else its first part) and sets `Prompt`; its ActionText follows the state (Open, Close, Locked, Unlock, No power). A prompt you set yourself keeps its own text. Triggering it sends `ToggleMechanism` to the server (`MessageKind::Request`), which checks the player is within the prompt's reach (plus 5 units), the lock and the power. A player holding `KeyItem` (an item in one of their or their character's ItemContainers, or a Tool of that name) unlocks and opens a locked one. A refusal fires `Denied(player, "Locked" | "NoPower")` on the server.
- **In the editor** (mechanisms M4; `editor` `properties/mechanism.rs`, `app/edits.rs` `place_mechanism`, `set_mechanism_pivot`; tests `app/mechanism_tests.rs`). Outside Play, a selected Mechanism's Properties shows **Open** (or **Close**), which moves its parts there with `mechanism::place` and writes `Openness` and `IsOpen`, so it starts that way in Play, and **Hinge on** Left, Right, Top or Bottom and **Slide** Front, Back, Left, Right, Up or Down, which make or move an Attachment named Pivot on its part (`mechanism::set_pivot`, `PivotPlace`; it's put back shut first) and set `Motion`. Every hinge edge swings the part toward its front (-Z). Each button is one undo step. Scripts see `Enum.MechanismMotion`.
- **Assembly inspector** (mechanisms M5; `properties/mechanism.rs` `assembly`). Anything else selected with Mechanisms inside it (a cabinet Model, a car, a door part, the Workspace) shows **Moving parts** in Properties outside Play: a row for each Mechanism inside (`mechanism::inside`, outer ones first), named by `mechanism::label` (its own name, or its part's while it's still called Mechanism; clicking it selects it), with a slider for how far open it is and a Locked box, plus **Open all** and **Close all**. Dragging a slider poses it there (`place`) and is one undo step (`record_many` over the Mechanism and the parts it moves, `mechanism::moved`). What you leave is how it starts in Play, so a product's configurations can be tried and saved without a script. A TransitLine shows none: the doors inside it are its buses', which the line makes and opens at each stop itself (a picked bus still shows them).
- **Opens as you walk up.** `Opens` (`DoorOpens`) is "WhenUsed" (the prompt, E; Properties: When you press E) or "WhenNear" (When you walk up). A "WhenNear" one makes no prompt: each step the server opens it when a player's character is within 8 units (`doors::NEAR`) of a part it moves, and closes it 1 second (`doors::LINGER`) after the last one leaves; a locked one opens, and unlocks, only for a player near it holding `KeyItem` (`doors::Approach`; tests `gameplay/src/door_approach_tests.rs`). Floor-plan doors do the same.
- **Scripts.** `Open()`, `Close()` and `Toggle()` return whether it's going there (false while locked, for Open and Toggle, or without power); `Lock()` and `Unlock()`. Scripts only: a LocalScript gets an error. Setting `IsOpen` directly skips the lock.
- **Events.** `Opened` and `Closed` as IsOpen changes, `StateChanged("Open" | "Closed" | "Locked" | "Unlocked")`; each side fires them as it sees the values change, so they fire on players' devices too.
- **Floor-plan doors** share the names (`IsOpen`, `IsLocked`, `Interactive`, `KeyItem`), the prompt texts and the script interface, but their leaves are generated on every device, so they swing themselves from the replicated `IsOpen` ([../editor/floor-plans.md](../editor/floor-plans.md)). A PlanOpening has `Close()`, `Toggle()`, `Lock()` and `Unlock()` and fires `Opened`, `Closed`, `StateChanged` and `Denied(player, "Locked")` from this system (`watched` lists both classes). It has no `Open()` method: its `Open` property is how far the door stands ajar, so scripts set `IsOpen = true` or call `Toggle()`. Their `DoorSystem` (`doors::toggle` returns `Err(Refused::Locked)`) refuses a locked toggle with `mechanism::deny`, and a player holding the door's `KeyItem` (`mechanism::has_key`) unlocks and opens it.

## Pickups and Counters

Coins to collect and a count on the screen with no script (the game jobs walk, 2026-12-30). Code: `crates/gameplay/src/pickups.rs` (`PickupSystem`); tests `pickup_tests.rs`; the editor's Insert > Coin in `editor` `app/coins.rs` (tests `app/coin_tests.rs`).

A `Pickup` goes inside a part. Insert > Coin makes an anchored gold disc named Coin (CanCollide off) with a Pickup and a `Sparkle` ParticleEmitter (Magic, Rate 0); the first coin also puts a `Counter` on a new Screen named Score, classed `game-hud` (a rounded box with its words centred) and makes `game-screens.css` if no stylesheet has a `.game-card` rule (see [Title screens](#title-screens)), in the same undo step. With a coin selected, the next one goes 5 units to the camera's right of it.

- **Who collects it.** The server, each frame in `step_health` (`pickups::step_server`): for each enabled Pickup not yet collected, the first player in Players order whose character has a part overlapping the Pickup's part (`physics::parts_in_part`) gets `Amount` added to their `Stat`, an IntValue in their `leaderstats` Folder (made when missing, so the leaderboard shows it). `IsCollected` turns on, the part's Transparency goes to 1 (kept and put back when it returns), every ParticleEmitter in the part emits 14 particles on the server (shared to devices), and `Collected(player)` fires on the server. With `RespawnTime` > 0 it comes back that many seconds later. Two players can't take one coin, and a player's device can't change a count.
- **Counters.** `Stat` and `Label` ("Coins 3 / 10"). `Goal` (`CounterGoal`): "AllOfThem" (default, every Pickup of its Stat in the world) or "Number" (`GoalNumber`). The server writes `Total` and, once, `ReachedBy` and `GoalReached(player)`: with a number, the first player whose stat gets there; with all of them, once every one is collected, whoever collected the most (the first of those tied). `pickups::needs_a_number` is true when the goal is all of them but a Pickup of that stat comes back, and the Counter's Properties says to pick a number. `AtGoal` (`CounterAtGoal`) "ShowMessage" shows `Message` to the player who reached it and "<name> reached the goal" to the others; "Nothing" keeps counting. Each device writes the Counter's `Text` for its own player (`pickups::counter_text`).
- **Starting over.** Starting the game over (`ScriptRuntime::start_over`, the PickupSystem's `start_over`) brings every Pickup back, clears the Counters' ReachedBy and sets those stats to 0, for the Win or Lose screen's Play again.
- **Scripts** read `IsCollected`, `Total` and `ReachedBy` (read-only) and set the rest; `player.leaderstats.Coins.Value` is the count.
- **Sound.** None yet: no fitting pickup sound ships in `assets/sounds`.

## Title screens

A title with a Start button, and nothing hurting the player before it, with no script (the game jobs walk, 2026-12-30). Code: `crates/gameplay/src/title_screen.rs` (`TitleScreenSystem`); tests `title_screen_tests.rs`; the editor's Insert > Title Screen in `editor` `app/title_screen.rs` (tests `app/title_screen_tests.rs`), built by `editor_tools::tree::title_screen`.

A `TitleScreen` goes inside a Screen. Insert > Title Screen (Interface ribbon, Insert ▸ UI, or search for title, start screen or main menu) makes a Screen named Title Screen in the Workspace (DisplayOrder 10) with a `Panel` filling it that dims the game world behind (lightly, `game-backdrop-light`, so the player sees what they're about to play) and a rounded `Card` in its middle holding a `Title` Label (the project's name, 64 pt), a `Subtitle` Label, a `Start` Button and a `Hint` ("or press Enter (A on a controller)"), and the TitleScreen, whose `Title` is the project's name. They're styled by a new `game-screens.css`, one look for the game's own screens (the title screen, Win or Lose and the coin Counter) matching the game menu's: the card (`game-card`, rounded with a hairline edge), its centred big words (`game-title`, `game-subtitle`), its ringed button (`game-button`, ringed because Enter presses it), the hint (`game-hint`) and a box at the screen's edge (`game-hud`). It's made only when no stylesheet has a `.game-card` rule yet, so a changed one is kept. All of it is one undo step, and the TitleScreen is selected.

- **Showing.** Each device shows its own player the Screen as the game starts (`Enabled`, read-only `IsShowing`) and writes the Labels and Button named `Title`, `Subtitle` and `Start` from `Title`, `Subtitle` (the Label is hidden while empty) and `ButtonText`.
- **Start.** A click or tap on the Start button (the system connects to its `Activated`), the UI's confirm action (Enter, a controller's A) or a controller's Start. The Screen hides on that device, the device tells the server (`TitleScreenStarted`), and the server fires `Started(player)`.
- **Holding the player** (`HoldPlayer`, on by default). While it shows, the device holds its player's movement (`holds_input`, as dialogue does), and the server keeps that player from harm: it turns their Health's `Invulnerable` on until they've pressed Start, and off again only when it turned it on. So a Damage Zone or an enemy can't hurt a player still on the title.
- **Scripts** call `Show()` and `Hide()` from a LocalScript (on the server they error) and hear `Started`. Starting the game over (`ScriptRuntime::start_over`, the Win or Lose screen's Play again) shows it to every player again and keeps them safe until they press Start again.

## Win or lose

"You win" or "You lose" and Play again, decided by the server, with no script (the game jobs walk, 2026-12-30). Code: `crates/gameplay/src/game_result.rs` (`GameResultSystem`, `step_server` from `step_health`); tests `game_result_tests.rs`; the editor's Insert > Win or Lose in `editor` `app/game_result.rs` (tests `app/game_result_tests.rs`), built by `editor_tools::tree::game_result`.

A `GameResult` goes inside a Screen. Insert > Win or Lose (Interface ribbon, Insert ▸ UI, or search for win, lose, game over or play again) makes a Screen named Win or Lose in the Workspace (DisplayOrder 20, hidden) with a dimmed `Panel` and a rounded `Card` holding a `Result` Label, a `PlayAgain` Button and a `Hint`, in `game-screens.css`'s look (as a title screen), and the GameResult, in one undo step, and selects it. Its `WinWhen` is what the game suggests: `KnockOutEnemies` when there's an Enemy Fighter, `CounterGoal` when there's a Counter, else `TouchPart` (Properties then asks for the part).

- **Winning** (`WinWhen`, decided on the server). `KnockOutEnemies`: the enemies are the Models with a Fighter the computer controls (`ControlledBy` Computer) that aren't a player's character; each knockout is the winner's Fighter's (`CombatSystem::take_knockouts`, from its `KnockedOut`). With `KnockOuts` N, the first player to knock out N wins; with 0, once every enemy is out, whoever knocked out the most. `CounterGoal`: the player a Counter's goal is reached by (its `ReachedBy`). `TouchPart`: the first player whose character touches `WinPart`. `Never`: only a Script's `Win(player)`. The server writes `Winner` and fires `Won(player)`.
- **Losing** (`LoseWhen`, Properties "You Lose When"). `HealthRunsOut` ("Your health runs out", the default): a player's character's Health reaches 0 (a Damage Zone, a fight); a fall off the world doesn't count, it puts them back at their checkpoint ([Checkpoints](#checkpoints)). `Falls` ("You fall"): their character falls off the world. `LivesRunOut` ("You run out of lives"): they're out `Lives` times (3), by health or a fall; their `Lives` stat (leaderboard, or a Counter of "Lives") counts what's left, and Play again gives them all back. `Never`: only a Script. A Script's `Lose(player)` too. Saved games keep the choice they had. The server fires `Lost(player)` and tells that player's device (`GameResultLost`).
- **Showing.** Each device shows the Screen to its own player (`Enabled`, read-only `IsShowing`) once someone has won or they lost: the `Result` Label says `WinText` to the winner, "Ana wins!" to everyone else, `LoseText` to a player who lost, and the `PlayAgain` Button says `ButtonText` (it and the `Hint` hidden without `PlayAgain`). The `Card` is classed `game-won` for the winner (gold) and `game-lost` for everyone else (red), so winning and losing look different at a glance. While it shows the player is held still (`holds_input`), and Enter or A presses Play again with no pointer, as the ringed button and its hint say. When the Counter's goal wins the game, the Counter keeps counting instead of showing its own `Message` too.
- **Play again** (a click or tap on the button, Enter, a controller's A or Start) asks the server (`GameResultPlayAgain`). The round is over once someone has won or every player has lost; then the server starts the whole game over: the Workspace goes back to how it was at the server's first step with a GameResult (each kept Instance's parent, name, properties and attributes put back; what was made since destroyed; what was destroyed made again), each enemy is destroyed and replaced by a fresh copy of itself as it started (kept out of the game), `Winner` goes back to nil and `Round` counts one more, every game system's `start_over` runs (`ScriptRuntime::start_over`: Pickups back and counts at 0, Mechanisms' runs and doors' walk-ups forgotten, the title screen again), and every player's `Checkpoint` goes back to nil and they get a new character on a SpawnPoint (`LoadCharacter`). A device following the server starts over as it sees `Round` change. Players' characters, Screens, the Camera, Terrain and scripts are left alone. A player who lost while others play on tries again alone: a new character from the start (no checkpoint), their counts at 0 and their lives back.
- **Properties.** A Counter whose goal wins the game says so, with **Win or Lose settings**; Win or Lose names its Counter (**Counter settings**), or says what's missing (no Counter, no part to touch, no Enemy Fighter). Only the settings that count show: Enemies to Beat (KnockOuts, 0 = all) only for knocking out enemies, Part to Touch only for touching a part, the button's words only with the button; `Winner`, `Round` and `IsShowing` (and a Pickup's `IsCollected`, a Counter's `Total` and `ReachedBy`, a title screen's `IsShowing`) only during Play (`properties::groups::only_in_play`). Counts (KnockOuts, a Counter's GoalNumber, a Pickup's Amount) are whole numbers.

## Checkpoints

A place players start from once they've reached it, with no script (the obstacle course walk, 2026-12-31). Code: `crates/gameplay/src/checkpoints.rs` (`CheckpointSystem`, `step_server` from `step_health` after Win or Lose); tests `checkpoint_tests.rs`; the editor's Insert > Checkpoint (Characters ▸ Spawn) makes a pad, `editor_tools::tree::checkpoint_pad` ([../editor/tree.md](../editor/tree.md)).

- **A pad** is any part with a `Checkpoint` inside. The server sets a player's `Player.Checkpoint` once their character's feet are over the pad's top (turned as the pad is), from 0.5 under its bottom to 1.5 over its top, so walking onto it or through it counts; the last one walked onto wins, and each player has their own.
- **Starting there.** `LoadCharacter` stands a player with a `Checkpoint` on it (the middle of the pad's top, rings round it when another player stands there, `save::checkpoint_spot`) instead of on a SpawnPoint.
- **Falling.** A character that falls off the world (`Players.FallOutHeight`) still runs out of Health (`Died` fires), and the server gives the player a new character at once, at their checkpoint or else on a SpawnPoint, without waiting `RespawnTime`, unless the fall lost them the game (`LoseWhen` `Falls`, or their last life).
- **Looks.** Each device turns its own player's pad the Checkpoint's `ReachedColor` (green) and keeps every other pad the color it first saw, so a player sees only their own checkpoint reached.
- **Scripts** can set `Player.Checkpoint` themselves, and `SaveService:SetCheckpoint` / `RestoreCheckpoint` work as before ([../architecture/saves.md](../architecture/saves.md)); a Checkpoint not in a part stands the character at its `Position`. Play again sets every `Player.Checkpoint` back to nil.
