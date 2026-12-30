---
description: "Inside a character's Model: makes it fight hand to hand."
---

# Fighter

```luau
Instance.new("Fighter")
```

Inside a character's Model: makes it fight hand to hand. ControlledBy Player: Primary attacks (hold it for a heavy attack) and Block holds the guard up. ControlledBy Computer: it fights by itself as an enemy, as well as its Skill says. Scripts call Attack, HeavyAttack and Block. Attacks play the Animator states of its Moveset over the state machine, turn to the nearest opponent ahead (AutoTarget) and land where the striking hand, foot or blade touches another character with a Health. A blow deals its damage (times DamageScale), holds both still for an instant and makes the other flinch, stagger or fall by its weight; a guard raised in time parries it. Fires AttackStarted, Hit, Blocked, Parried and KnockedOut.

It also has every member of [Instance](Instance.md).

### Properties

#### Enabled

```luau
Fighter.Enabled: boolean
```

Off, it doesn't attack, block or react, and its character moves as it would without it.

#### Moveset

```luau
Fighter.Moveset: EnumFighterMoveset | "Unarmed" | "Sword"
```

The attacks it plays. Unarmed: a jab, a cross and a hook that chain into each other (holding Primary through the jab finishes with the hook), and a shoulder charge from rest that knocks down. Sword (with a Tool in the right hand): three slashes and a heavy combo. Each plays its Animator state from the character's state machine, such as BoxingJab. With bare hands and AutoTarget on, the character stands in a fighting stance (FightStance) between blows, and holds Guard while the guard is up.

#### ControlledBy

```luau
Fighter.ControlledBy: EnumFighterControl | "Player" | "Computer" | "Nothing"
```

Who fights with it. Player (the default): the player whose character it's in, with their keys: Primary attacks (hold it for a heavy attack) and Block (F, or the left trigger) holds the guard up. Computer: the game itself, as an enemy, with no script: it walks up to the nearest player's fighter (or, with none, the nearest other fighter), circles just out of a jab's reach, steps in to throw a jab, a combo or a heavy blow, and sometimes raises its guard as the other swings, as its Skill says. It runs on the server in a multiplayer game. A character whose Fighter is the computer's never becomes a player's character, even placed in the World before Play. Nothing: only scripts make it fight (Attack, HeavyAttack, Block).

#### Skill

```luau
Fighter.Skill: number
```

How well the computer fights with it (ControlledBy Computer), from 0 (easy) to 1 (hard): harder, it waits less between attacks, closes in faster, combos and throws heavy blows more often and guards more. 0.5 is the combat sample's opponent.

#### PlayerControlled

```luau
Fighter.PlayerControlled: boolean
```

The older switch for ControlledBy, kept for games made before it: off, a Fighter ControlledBy Player is left to scripts, as Nothing is. New games set ControlledBy instead.

#### DamageScale

```luau
Fighter.DamageScale: number
```

Times every blow's damage: 2 hits twice as hard. The damage goes through the struck character's Health.

#### AutoTarget

```luau
Fighter.AutoTarget: boolean
```

On, each attack turns to the nearest opponent ahead within TargetRange and steps in to reach it, so blows land without exact aiming.

#### TargetRange

```luau
Fighter.TargetRange: number
```

How far it looks for an opponent to turn to, in units (12 is about 4 m).

#### FallWhenKnockedOut

```luau
Fighter.FallWhenKnockedOut: boolean
```

If true, its character falls to the floor as a ragdoll when its Health runs out, as an Avatar's RagdollOnDeath makes it, with or without an Avatar. A character with no Avatar that a script has already put down (a ragdoll on, or its controller's Movement "Dead") is left alone. False for a Fighter made by Instance.new, so a game that handles its own knockouts plays as before; true for one made by Insert > Fighter or PlayerSetup's CharacterFighting.

#### State

```luau
Fighter.State: string
```

Read-only: "Ready", "Attacking", "Blocking" or "Stunned" (reeling from a hit, a blocked blow or a parry, or knocked down).

#### CurrentAttack

```luau
Fighter.CurrentAttack: string
```

Read-only: the name of the attack playing, such as "Jab", or empty.

#### Target

```luau
Fighter.Target: Instance?
```

Read-only: the character it last turned to, or nil.

### Events

#### AttackStarted

```luau
Fighter.AttackStarted: Signal
```

Fires as an attack starts, with its name (such as "Jab").

#### Hit

```luau
Fighter.Hit: Signal
```

Fires when a blow lands, with the character struck, the damage dealt and the blow's weight: "Light", "Medium", "Heavy" or "Knockdown". On the server, and in a game on one device its ClientScripts too.

#### Blocked

```luau
Fighter.Blocked: Signal
```

Fires when a blow is blocked, with the character that blocked it and whether its guard broke (a heavy blow breaks it).

#### Parried

```luau
Fighter.Parried: Signal
```

Fires when the guard went up just as a blow arrived: the attacker, this Fighter, reels back. It gets the character that parried.

#### KnockedOut

```luau
Fighter.KnockedOut: Signal
```

Fires when this Fighter's blow takes the other's Health to 0, with the character knocked out (after its Hit or Blocked): a win. A knockout by anything else (a Damage Zone, a script) fires only that Health's Died.

### Functions

#### Attack

```luau
Fighter:Attack(name: string?): ()
```

Attacks: the next attack of the combo playing, or the moveset's first from rest; `name` starts that attack instead (such as "Hook"). Pressed a little early, it waits for the moment it can. In a ClientScript only the player's own character's Fighter.

#### HeavyAttack

```luau
Fighter:HeavyAttack(): ()
```

A heavy attack: the combo's heavy finisher, or the moveset's heavy attack from rest.

#### Block

```luau
Fighter:Block(held: boolean?): ()
```

Raises the guard (true, the default) or lowers it (false). A guard raised just before a blow arrives parries it.

