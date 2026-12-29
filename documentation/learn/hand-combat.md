---
description: Punch, combo, block and parry with the Fighter, try it against a sparring partner in the Hand Combat sample, and give your own characters and enemies a Fighter.
icon: shield
samples: [combat]
---

# Hand combat

A **Fighter** inside a character makes it fight hand to hand: punches and combos, a heavy blow, a guard that blocks and parries, and hits that hurt, stagger and knock down. Players fight with the mouse and keyboard, and scripts fight with the same moves for enemies.

## 1. Try it in the sample

On the start screen, open **Learn › Hand combat** and, under **Try it in a sample**, press **Open sample** beside **Hand Combat**. Press **Play**. A sparring partner walks up to you, circles just out of your reach and steps in to punch. Knock it out to win the round, and a new one steps in. You wear blue and the partner red. The score and both fighters' health are at the top of the screen, and the controls are on a panel at the bottom, which fades once you've thrown a few blows:

| Do this | To |
|---|---|
| **Left click** | Punch. Click again during a punch for the combo: jab, cross, hook. |
| **Hold left click** | Throw a heavy blow. During the jab it ends the combo with the hook. From standing it's a shoulder charge that knocks down. |
| **F** (or the left trigger) | Hold up your guard. A guard raised just as a blow arrives **parries** it, and the attacker reels. |
| **W A S D**, **Shift**, **Space** | Move, run and jump. A punch thrown while walking keeps your legs walking. |

A light blow makes the other flinch, a medium or heavy one staggers them back, and the charge knocks them down until they get up. A heavy blow breaks a guard.

## 2. How the sample is made

- **Your character** gets a Fighter from `Fighters.server.lua`, which puts one in every player's character as it spawns. That's all a player needs to fight. It also adds a Humanoid with **RagdollOnDeath** on, so a knocked-out fighter falls to the floor instead of standing.
- **The opponent** is a copy of the players' own character with a Fighter left to its script (**PlayerControlled** off, as **Controlled by** Nothing does), so the script shows how an enemy is made by hand. (Insert › Enemy Fighter makes one with no script: step 4 below.) `Opponent.server.lua` walks it up to you and calls `fighter:Attack()`, `fighter:HeavyAttack()` and `fighter:Block(true)`. The numbers at the top of that script set how close it gets, how often it attacks, combos, throws a heavy blow and guards. Change them and press Play again to make it harder or easier.
- **The HUD** is the `Hud` Screen in the World, and `Hud.client.lua` fills in the health and the score that the opponent's script keeps.
- **The colours** are two looks in the World's **Looks** folder, `BlueCorner` and `RedCorner`: each a HumanoidDescription that wears the plain T-shirt tinted. The scripts put them on with `humanoid:ApplyDescription(look)`.

## 3. Give your own characters a Fighter

1. Select a character's Model in the Explorer: the default character, or any character with a skinned Body, an Animator, a Health and a controller.
2. Choose **Insert › Fighter**, then press Play. A character placed in the World fights at once, and falls to the floor when it's knocked out.
3. For the characters players spawn as, select **PlayerSetup** in the Explorer and turn on **Players fight hand to hand** under Characters in Properties. Each player then spawns with a Fighter, no script needed. (The sample predates this and adds them from `Fighters.server.lua`.)
4. For an enemy, choose **Insert › Enemy Fighter**. It stands where you're looking, and during Play it walks up to you, circles just out of reach, steps in to punch and sometimes raises its guard, with no script. Drag its Fighter's **Skill** slider from Easy to Hard. (Any Fighter fights by itself once its **Controlled by** is Computer.)
5. To fight with an enemy from your own Script instead, set its Fighter's **Controlled by** to Nothing and call `fighter:Attack()`, `fighter:HeavyAttack()` and `fighter:Block(true)`, as `Opponent.server.lua` does.

The Fighter's properties (**Moveset** Unarmed or Sword, **DamageScale**, **AutoTarget** and **TargetRange**), its `Hit`, `Blocked` and `Parried` events and how a blow lands are on the [Fighter](../api/classes/Fighter.md) page. In a multiplayer game everyone's blows are judged on the server where the attacker saw the other player, and your own punches start on your screen the moment you click.
