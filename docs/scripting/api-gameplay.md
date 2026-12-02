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
