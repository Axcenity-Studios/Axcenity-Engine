# Hand combat: the Fighter

A `Fighter` inside a character's Model makes it fight hand to hand: punches, a sword's slashes, blocks and parries, with damage through its opponents' Health and reactions that play over their animation. The research and plan are in [../research/hand-combat.md](../research/hand-combat.md).

## Setting one up

Select a character's Model (the default character, or any Model with a skinned Body that has an Animator, a Health and a character controller) and choose Insert ▸ Fighter. That's all for the player's character: press Play.

- **Left click** (Primary, or the right trigger) attacks. Pressing again during an attack chains the combo: Jab, Cross, Hook.
- **Hold left click** for a heavy attack: during the Jab it finishes with the Hook; from rest it's a shoulder Charge that knocks down.
- **F** (the Block action, or the left trigger) holds the guard up. A guard raised just as a blow arrives parries it.

With bare hands (Moveset Unarmed) the character doesn't punch while it holds a Tool, so a gun still fires. With Moveset Sword it fights only with a Tool in its hand.

## Properties

| Property | What it does |
|---|---|
| `Enabled` | Off, it doesn't attack, block or react. |
| `Moveset` | `Unarmed` (Jab, Cross, Hook, Charge) or `Sword` (SlashA, SlashB, SlashC, Heavy). Each plays the Animator state of the same name from the character's state machine (`PunchJab`, `PunchCross`, `Hook` then `HookRecover`, `ShieldBash`, `SwordSlashA`...). |
| `PlayerControlled` | On, the player whose character it's in fights with their keys. Off, only scripts make it fight (an enemy). |
| `DamageScale` | Times every blow's damage. |
| `AutoTarget` | On, an attack turns to the nearest opponent ahead within `TargetRange` and steps in to reach it. |
| `TargetRange` | Units it looks for an opponent within (12, about 4 m). |
| `State` | Read-only: `Ready`, `Attacking`, `Blocking` or `Stunned`. |
| `CurrentAttack` | Read-only: the attack playing, or empty. |
| `Target` | Read-only: the character it last turned to. |

## Scripts

```lua
local fighter = script.Parent.Fighter
fighter:Attack()          -- the next attack of the combo, or the first
fighter:Attack("Hook")    -- that attack from rest
fighter:HeavyAttack()
fighter:Block(true)       -- raise the guard; Block(false) lowers it

fighter.Hit:Connect(function(model, damage, weight)
    print(model.Name, damage, weight) -- weight: Light, Medium, Heavy or Knockdown
end)
fighter.Blocked:Connect(function(model, broke) end)
fighter.Parried:Connect(function(model) end)
fighter.AttackStarted:Connect(function(name) end)
```

A Script can call these on any Fighter; a ClientScript only on the player's own character's (on a device that follows a server, they're sent to it).

## How a blow lands

- Each attack's window (when it can hit) comes from its clip: the frames where the striking hand, foot or blade moves fastest away from the chest, or the clip's `HitStart` and `HitEnd` events if it has them. A press during the attack chains the combo once the blow is past; pressed a little early (0.3 s), it waits for that moment.
- While the window is open, the striking hand, foot or blade is swept against every other character with a Health: its body's capsules where the last frame posed it (a dedicated server, which poses nothing, uses its root part). Each character is struck once per attack.
- A hit deals the attack's damage through the Health (its `Damaged` source is the attacker), holds both still for an instant (hit stop: 0.05 to 0.14 s by weight), and the one struck reacts by the blow's weight:
  - **Light**: a flinch through its Ragdoll (if it has one, off), else `HitReact` at half weight.
  - **Medium**: `HitReact` and a short stagger, pushed back.
  - **Heavy**: `HitHead` (a blow to the head) or `HitReact`, a longer stagger, pushed back further.
  - **Knockdown**: `Knockback` (it lies there), a knock off its feet, then `GetUp` after 1.8 s.
- A guard facing the blow (70° each side) blocks it: no damage, and the blocker is held a moment. A heavy blow breaks the guard: a quarter of the damage, and it staggers. A guard raised within 0.18 s of the blow parries it: the attacker reels back and can't act for a moment. A character rolling (its controller's `Roll`) isn't touched.
- While attacking, the character moves at 0.3 of its speed and turns at most 270° a second; blocking, at 0.45. The fight sets the controller's `LookTarget` (where the character has one) to the opponent and eases its Animator's `combat_weight` to 1 while it owns the pose, so foot placement keeps the feet planted and hand placement lets go.

Attacks and reactions play as AnimationTracks over the state machine (each one an `Animation` the Fighter adds to the Animator, named after its clip), so a project's own clips work: give the state machine states with the names above, or a state machine whose states play your clips.

## Limits now

- Attacks play on the whole body: an attack while walking stops the walk's legs (an upper-body layer is stage C4).
- The sword's blade is a capsule along the forearm, as long as the Tool's longest side.
- In a game with a server, a joined player's attack starts when the server hears of it (no prediction yet, stage C5); `Hit`, `Blocked` and `Parried` fire on the server and, in a game on one device, its ClientScripts.
