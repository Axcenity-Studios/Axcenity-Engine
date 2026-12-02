# Abilities and Effects

Phase 76: a small version of a gameplay ability system, over the attributes and tags every Instance has. Code: `crates/gameplay/src/ability.rs` (state and Lua) and `ability_system.rs` (the game system: hooks, `step_abilities`, `ability_bar`; roadmap L7), `crates/core/src/ability.rs` (`AbilitySlot`), `crates/ui/src/ability_bar.rs`. The example is `crates/samples/projects/abilities` (Q casts a Fireball, R heals, the yellow pad stuns), with game tests in its `tests/`.

## Ability

An `Ability` in a Model or a Player. Its **holders** are that parent, plus that Player's character or that character's Player.

| Property | Does |
|---|---|
| `Cooldown` | Seconds after activating before it can activate again. |
| `CostAttribute`, `CostAmount` | Activating spends `CostAmount` of the first holder's number attribute `CostAttribute` (Mana 20). Less than that blocks it. Empty costs nothing. |
| `ActivationKey` | The input map action that activates it for the player who holds it. Empty: scripts only. |
| `BlockedByTags` | Comma-separated tags; any holder having one, or a tag under one (`Status` blocks `Status.Stunned`), blocks it (`Stunned`). |
| `Requires` | A [condition](api-gameplay.md#conditions), as JSON, its holder must meet: `{"attribute": "Level", "atLeast": 5}`. It's checked on the character, else the parent. Empty: none. |
| `GrantsTags`, `Duration` | While active (`Duration` seconds after activating), the character (else the parent) has these tags. Duration 0 ends at once. |
| `Icon` | The ability bar's picture; empty shows its Name. |
| `CooldownLeft`, `Active` | Read-only, kept by the server. |

- `CanActivate()` returns `true`, or `false` and why ("it's cooling down (2.1 s left)", "its holder has the Stunned tag", "its holder doesn't meet its Requires (its Level is 2, below 5)", "its holder hasn't 20 Mana", "it's already active").
- `Activate()` in a Script activates it if it can and returns whether it did. In a ClientScript it sends a request to the server (if it passes the local check) and returns whether it asked.
- `Cancel()` (Scripts) ends it early: tags off, `Ended(true)`. The cooldown carries on.
- Events, on both sides of the device that runs the server: `Activated(player)` (nil for a Script), `Ended(cancelled)`, `CooldownChanged(left)` as a cooldown starts (`Cooldown`) and ends (0). A script on `Activated` does what the ability does (the damage); cost, cooldown and tags need no script.
- A tag an Ability or Effect gives is taken off when its last giver ends; a tag the holder had from elsewhere is left on.

## Effect

An `Effect` is active while its Parent is a Model in the Workspace. Keep templates elsewhere (ReplicatedStorage, ServerStorage, inside an Ability).

| Property | Does |
|---|---|
| `Attribute` | What it changes on its Model: a number property of its Health (`Health`, `MaxHealth`, `RegenRate`), else of its character controller (`WalkSpeed`, `JumpHeight`: the Avatar's fields), else the Model's number attribute (a missing one counts as 0). Empty changes nothing (a tag-only effect, such as a stun). |
| `Operation` | `Enum.EffectOperation.Add`, `Multiply` or `Override` (sets the value to Amount; as a lasting change it wins over every Add and Multiply on the stat until it goes); each stack of Add or Multiply does it again. Adding below 0 to `Health` is `TakeDamage` (source: the Effect; Invulnerable and ForceFields apply), above 0 is `Heal`. |
| `Amount` | What it adds or multiplies by. |
| `Duration` | 0: instant, changes once and is destroyed. Above 0: lasts that long, then is destroyed. Below 0: until removed. |
| `Period` | With a Duration: above 0 changes again every `Period` seconds, for good (first change after one period; a 10 s poison with Period 1 hits 10 times). 0 makes one lasting change: a modifier on the stat, taken off when it ends or is removed (see Stats below). A lasting change to a Health's `Health` itself is made and undone (subtracted, or divided by the factor). |
| `MaxStacks` | `ApplyEffect` again adds a stack up to this, and starts the Duration over. With `Independent`, the most copies. |
| `StackPolicy` | What `ApplyEffect` again does (AE-01.1). `Refresh` (the default, as before): a stack, and the Duration starts over. `Extend`: one copy, and its Duration is added to the time left. `Independent`: another copy with its own time and its own change, up to `MaxStacks` copies; past that, the oldest starts over. `Strongest`: another copy with its own time, but only the copy with the largest change (the biggest Add, the factor furthest from 1, the highest Override) applies; the others wait, with no change and no ticks, and the next strongest takes over when it ends. |
| `Source` | Who or what applied it: `ApplyEffect`'s second argument. `RemoveEffectsFrom` uses it. Applying it again sets it to the latest source. |
| `GrantsTags` | Tags its Model has while it's active. |
| `Stacks`, `TimeLeft` | Read-only. |

`model:ApplyEffect(effect, source?)` (Scripts) copies the template onto the Model, or does what its `StackPolicy` says with the copy of the same Name already there; it returns that Effect, or nil for an instant one. `model:RemoveEffectsFrom(source)` (Scripts) removes the Effects whose `Source` is `source` at once, taking their changes back, and returns how many. Effects placed by other means (dragged in, `Parent` set) start at the next abilities step. Removing an Effect (`Destroy`, or moving it out of its Model) stops it at the next step: a lasting change is taken off, periodic changes already made stay.

### Stats

Feature expansion AE-01.1 (Decision S1, `crates/gameplay/src/stats.rs`). The number an Effect changes (an attribute, or its Health's or character controller's number property, such as `MaxHealth` or `WalkSpeed`) is a **stat**. `GetAttribute` (or the property) reads its *current* value. While lasting Effects are on it, the server keeps its *base* and works the current value out from both: (base + the Adds) × the Multiplies, whatever order they came in. So an Add and a Multiply removed in either order give the base back exactly, and a new stack replaces that Effect's modifier.

- `model:GetStatBase(name)` is the base: the value without the lasting Effects, or the value when none are on it. Both sides.
- `model:SetStatBase(name, base)` (Scripts) sets the base, and the current value is worked out again.
- Anything else that changes the current value meanwhile (an ability's cost, a script's `SetAttribute`, an instant or periodic Effect) changes the base by what gives that value under the same modifiers. So spending 20 Mana under a +50 Mana buff still leaves 20 less once the buff ends.
- While modifiers are on a stat, its base is also kept as the attribute `<name>Base` beside it (`StrengthBase`, or `MaxHealthBase` on the Health), so a world saved mid-effect loads the same, and players' devices read it. It's removed with the last modifier.

## Data tables

`DataService:CreateAbility(table, key)` and `CreateEffect(table, key)` make one from a row ([../project/data-tables.md](../project/data-tables.md)): named after the key, with no Parent; a column named after a property sets it (an enum column's option names the item), and other columns become attributes (`fireball:GetAttribute("Damage")`).

## Steps and the network

- `axcenity_gameplay::step_abilities(runtime, world, seconds)` runs in frame step 1 after `step_tools`, on every device: the local player's Abilities whose action was just pressed (once per press; nothing while a Sequence locks input) ask to activate. On a host or single player the request is served at once; a device following a server sends it (`MessageKind::Activate`, `WireKind::Activate`, protocol 7) and predicts the cooldown so the ability bar sweeps the same frame.
- The server serves requests only for an Ability the asking player holds, checking cost, cooldown and tags again; a modified client that clears its own cooldown still gets one activation per cooldown (`net/src/ability_tests.rs`). The host accepts `Activate` only for an Ability outside the server-only services.
- `step_health` (step 4, server only) then counts cooldowns, active abilities and Effects down. `CooldownLeft`, `Stacks`, `TimeLeft` and the Effects themselves replicate as ordinary properties and Instances.
- The **ability bar** (`axcenity_gameplay::ability_bar` → `ui::ability_bar_items`) sits at the bottom right in the player and editor Play: one slot per held Ability with an `ActivationKey`, its icon or name, its key, and while cooling down a dark sweep from the top that shrinks with the cooldown and the seconds left. `Ability` rules style slots, `Ability::key` the key.
- Editor: the ribbon's Gameplay ▸ Character menu offers Ability and Effect beside Health and Damage Zone, with their own icons.

Tests: `gameplay/src/ability_tests.rs`, `net/src/ability_tests.rs`, `ui/src/ability_bar.rs`, and `crates/samples/projects/abilities/tests/abilities.spec.lua`.
