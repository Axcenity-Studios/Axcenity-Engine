# Hand combat: the Fighter

A `Fighter` inside a character's Model makes it fight hand to hand: punches, a sword's slashes, blocks and parries, with damage through its opponents' Health and reactions that play over their animation. The research and plan are in [../research/hand-combat.md](../research/hand-combat.md).

## Setting one up

Select a character's Model (the default character, or any Model with a skinned Body that has an Animator, a Health and a character controller) and choose Insert ▸ Fighter. That's all for the player's character: press Play. For the characters players spawn as, select PlayerSetup and turn on **Players fight hand to hand** under Characters in Properties (`CharacterFighting` in scripts, off by default): each player's character gets a Fighter as it spawns, if its prefab has none, and its feet are planted (its controller's `FootPlacement`), so they step as it moves in and out to punch.

A Fighter made by Insert ▸ Fighter or by `CharacterFighting` has `FallWhenKnockedOut` on: when its character's Health runs out it falls as a ragdoll, with or without an Avatar, so no script is needed to knock someone down for good. A Fighter made by a script (`Instance.new("Fighter")`) has it off, so a game that already handles its own knockouts plays exactly as before; a character a script has already put down (a ragdoll on, or its controller's `Movement` "Dead") is left to that script either way.

For an enemy that fights with no script, choose Insert ▸ Enemy Fighter (under Gameplay, after Character): a Character with a Fighter whose **Controlled by** (`ControlledBy`) is **Computer**, `FallWhenKnockedOut` on and its controller's `FootPlacement` on. Or set any Fighter's Controlled by to Computer. During Play the computer (`gameplay/src/combat_system/computer.rs`, a port of the sample's `Opponent.server.lua`) walks it up to the nearest fighter that isn't the computer's (a player's; with none, the nearest other fighter, so two computer fighters on their own fight each other), circles just out of a jab's reach (3.4 units for 5-unit-tall fighters, scaled by their heights; nearer than 2.8 it backs out), steps in to throw a jab, a combo or a heavy blow when its pause runs out (its Fighter steps it back out after), and now and then raises its guard for 0.6 s as the other swings. **Skill** (0 easy to 1 hard, a slider in Properties shown while Controlled by is Computer) sets the pause between attacks (1.5 to 2.6 s easy, 0.45 to 1.1 s hard), how fast it closes in (0.45 to 0.8 of its walk speed), and how often it combos (0.15 to 0.8), throws a heavy blow (0.08 to 0.3) and guards (0.05 to 0.65); 0.5 is the sample's opponent. It moves its character through the controller's `MoveDirection` and fights through the same asks `Attack`, `HeavyAttack` and `Block` make, on the server (or a game on one device), so in a multiplayer game it runs on the server only. A character whose Fighter is the computer's is never taken as a player's character (`character` `find.rs` `computer_driven`), even placed in the World before Play. Its dice are its own per Fighter, so a run plays the same each time. **Nothing** leaves the Fighter to scripts only. The older `PlayerControlled` still works: off, a Fighter Controlled by Player is left to scripts as Nothing is (Properties shows it only while it's off).

- **Left click** (Primary, or the right trigger) attacks. Pressing again during an attack chains the combo: Jab, Cross, Hook.
- **Hold left click** for a heavy attack: during the Jab it finishes with the Hook; from rest it's a shoulder Charge that knocks down.
- **F** (the Block action, or the left trigger) holds the guard up. A guard raised just as a blow arrives parries it.

With bare hands (Moveset Unarmed) the character doesn't punch while it holds a Tool, so a gun still fires. With Moveset Sword it fights only with a Tool in its hand.

## Sample: Hand Combat

`crates/samples/projects/combat` (Learn ▸ [Hand combat](../../documentation/learn/hand-combat.md)): a ring, the player's character with a Fighter (`Fighters.server.lua`) and a sparring partner, a copy of the StarterCharacter with a Fighter whose `PlayerControlled` is off. Every fighter also gets a Humanoid with `RagdollOnDeath` on, so a knocked-out one falls (the default character has no Humanoid, and without one it stays standing at 0 Health). `Opponent.server.lua` walks it up to the nearest player (`MoveDirection`), attacks at random pauses with combos, heavy blows and a guard raised against some of the player's swings (its numbers are at the top), keeps the rounds won and lost on the World's attributes and puts a new one in 3 s after a knockout. The first opponent steps in once a player has a character, since a character placed before a player joins becomes theirs. `Hud.client.lua` shows both fighters' health, the score and the controls, on a dark panel that fades once the player has thrown three blows (a jab, cross and hook are three). The two fighters wear the World's two looks (`Looks` folder: HumanoidDescriptions `BlueCorner` and `RedCorner`, the library's T-shirt tinted blue and red), put on with `Humanoid:ApplyDescription`; making or opening a copy of a sample brings in the clothes any look in its world wears (`project::add_missing_game_character`), though the default character doesn't wear them. Like the Arena, its default character is left out of Git and written when it's opened or copied (`project::add_missing_game_character`). Test: `player` `template_tests/sparring.rs` (it walks up and hits the player, a jab knocks it out, the score shows it, a new one steps in; the fighters wear their colours and the controls fade). Side-view strips of each blow, frame by frame: the ignored test `write_combat_strips` in `template_tests/sparring/strips.rs`. A short film of a fight at normal speed (circling, the combo, a held guard, the charge, the fall and getting up), from the game's camera and then the side: the ignored test `write_combat_clip` in `template_tests/sparring/clip.rs`.

## Properties

| Property | What it does |
|---|---|
| `Enabled` | Off, it doesn't attack, block or react. |
| `Moveset` | `Unarmed` (Jab, Cross, Hook, Charge) or `Sword` (SlashA, SlashB, SlashC, Heavy). Each plays its Animator state from the character's state machine (`BoxingJab`, `BoxingCross`, `BoxingHook`, `ShoulderCharge`, `SwordSlashA`...). |
| `ControlledBy` | **Controlled by** in Properties: `Player` (the player whose character it's in fights with their keys), `Computer` (the game fights with it as an enemy, by its `Skill`) or `Nothing` (only scripts). |
| `Skill` | How well the computer fights, 0 (easy) to 1 (hard); 0.5 by default. Only with `Computer`. |
| `PlayerControlled` | The older switch: off, a Fighter Controlled by Player is left to scripts (as `Nothing`). |
| `DamageScale` | Times every blow's damage. |
| `AutoTarget` | On, the character squares up to the nearest opponent within `TargetRange` (it turns to face them, and within 2 m keeps facing them as it walks, so it circles and backs off facing them; and stands in the fighting stance), and an attack steps in to reach them. Bare-handed, once its blows are done it steps back out to where it stood before it stepped in (over 0.4 s). |
| `TargetRange` | Units it looks for an opponent within (12, about 4 m). |
| `FallWhenKnockedOut` | On, its character falls as a ragdoll when its Health runs out, with or without an Avatar (an Avatar's `RagdollOnDeath` does the same). Off for a Fighter a script makes; on for one Insert ▸ Fighter or PlayerSetup's `CharacterFighting` makes. |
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

## The stance and the guard

With bare hands and an opponent squared up to (`AutoTarget`), the character stands in a loose boxer's stance between blows (`FightStance`, played round and round): side on, lead foot forward, knees bent, hands up and half closed, chin down, its feet about a quarter of a metre apart across and the knees soft, bouncing on the balls of its feet (1.8 cm, eight times over the 4.4 s loop), each fist going round a small loop and the head swaying, its weight going from foot to foot and its chest breathing. Twice a loop its head slips off the line, and once its lead hand feints (`fight_stance.py` version 4). Each fighter bounces a little quicker or slower than the next (up to 8%) and from its own place in the loop, so two fighters are never in step. Its eyes stay on the one it's squared up to (the controller's `LookTarget`), down on the floor too. Its blows play over it, and it keeps it through a blow that doesn't put it down. Holding the guard plays `Guard` instead (both fists at the face, elbows in) for as long as it's held; with a sword, or a state machine without `Guard`, the sword block is held part way. A state machine without `FightStance` just stands between blows.

The default character's blows are boxing ones from that stance: the `BoxingJab` (lead hand, arm nearly straight, shoulder turned in), the `BoxingCross` (rear hand, the hip and shoulder turning through and the back heel up), the `BoxingHook` (rear hand round in an arc at head height, the hips turning) and the `ShoulderCharge` (the lead shoulder low into the chest, the head tucked to the side). Each starts at the hips: the hips turn first, the chest follows and turns on a little past the blow before it settles, and the fist comes last (`punches.py` version 2; before, everything started and stopped on the same frame). Each blow plays up to 6% quicker or slower than the last (`Fighter` pace, the same on the server and on the device that guesses at it), so no two jabs are alike. They are made by script without Blender (`assets/characters/human/fight_stance.py`, `punches.py`, `body_blows.py`). Their `HitStart` events sit on the frame the fist (or the shoulder) gets to near full reach, so a blow counts, and the one struck starts to give way, as it arrives rather than on the way out.

A fighter in the stance struck by a light, medium or heavy blow reacts as a boxer does: its guard stays up, its head and shoulders give way the way the blow goes, and it gives ground with a step (a light blow pushes it back about 0.2 m, a heavier one more). `BoxingHitHead` (a blow coming straight on: the chin up and back), `BoxingHitLeft` (a blow that arrives on its left side, or travels to its right: the head turned well round to the right, the shoulders with it), `BoxingHitRight`, and `BoxingHitBack` (a blow from behind: the head knocked forward and down), picked from the blow's direction (from behind while more than half of it goes the way the one struck faces, else straight on while less than 0.4 of it is sideways). A light blow (the jab) gives way at under half of a cross's or hook's (`BOXER_LIGHT`, 0.45), so the harder blows read as harder. No ragdoll flinch then, so the arms aren't swung out of the guard. A fighter not in the stance, or a state machine without these states, reacts as below. Made by `hit_reactions.py`.

## How a blow lands

- Each attack's window (when it can hit) comes from its clip: the clip's `HitStart` and `HitEnd` events if it has them (the default character's boxing blows and shoulder charge do), else the frames where the striking hand, foot or blade moves fastest away from the chest. A press during the attack chains the combo once the blow is past; pressed a little early (0.3 s), it waits for that moment.
- While the window is open, the striking hand, foot or blade is swept against every other character with a Health: its body's capsules where the last frame posed it (a dedicated server, which poses nothing, uses its root part). Each character is struck once per attack. With a target (`AutoTarget`), the attack steps in (its lunge) to where its blow reaches into the target, not just to its skin: a punch to just short of the target's middle (its fist in the face of a fighter in the stance, not past the back of the head; from behind, as far past the middle, into the back of the head), a sword or kick 0.15 m in. The Charge is thrown with the body's weight, so it reaches 0.15 m past its forearm, across the gap two characters' controllers keep between them. The lunge stops where it was aimed: its speed isn't kept as the controller's momentum.
- A hit deals the attack's damage through the Health (its `Damaged` source is the attacker), holds both still for an instant (hit stop: 0.05 to 0.14 s by weight), and the one struck reacts by the blow's weight:
  - (A fighter in the stance takes the boxer's reactions above for Light, Medium and Heavy blows.)
  - **Light**: a flinch through its Ragdoll (if it has one, off), else `HitReact` at half weight.
  - **Medium**: `HitReact` and a short stagger, pushed back.
  - **Heavy**: `HitHead` (a blow to the head) or `HitReact`, a longer stagger, pushed back further.
  - **Knockdown**: `KnockedDown`, falling from the moment it's struck (the feet left behind, the hips folding, the hands reaching back for the floor, the chin tucked so the head lands after the shoulders, on its back by 0.65 s), then lying (the head back on the floor, a knee up, an arm out, breathing), pushed back with the feet only a few centimetres off the floor, then `BoxingGetUp` after 1.8 s (the library's `GetUp` with the hands brought in to the chest, the elbows bent, as the body comes up; a state machine without it gets `GetUp`), faded in over the settled pose (0.4 s). It stays `Stunned` and its controller down until it's two thirds of the way up (`RISE_AT`); then its stance comes in over 0.3 s, the guard rising and the body turning to its opponent as the legs straighten. Between two of the fight's own clips the one going out stays at full weight under the one coming in until it's in (both fading at once let the standing state machine show through halfway, and a lying body tipped up stiff).
- A guard facing the blow (70° each side) blocks it: no damage, and the blocker is held a moment. A heavy blow breaks the guard: a quarter of the damage, and it staggers. A guard raised within 0.18 s of the blow parries it: the attacker reels back and can't act for a moment. A character rolling (its controller's `Roll`) isn't touched.
- While attacking, the character moves at 0.65 of its speed for a light blow, 0.5 for a medium one and 0.3 for a heavy one, and turns at most 270° a second; blocking, at 0.45. Walking, an attack or the guard plays over the upper body only (the track's `LowerBodyWeight` eases to 0), so the legs keep walking under the punch; standing, or stepping in at a target, the clip's own footwork plays. The fight sets the controller's `LookTarget` (where the character has one) to the opponent and eases its Animator's `combat_weight` to 1 while it owns the pose, so foot placement keeps the feet planted and hand placement lets go.

## What a blow looks and sounds like

Fights aim to look like real ones, so a hit shows no sparks or flashes:

- **A dull thud** where the blow landed, by its weight: the `Light` set for a light blow (and, quieter and duller, for a blow on a raised guard), `Body` for a medium one (and a parry), `Heavy` for a heavy blow or a knockdown, and `Fall` as a knocked-down body meets the ground. Each take differs a little in pitch and loudness. They are CC0 recordings built into the engine (`assets/sounds/hits/`); to use your own, put a Folder named `Hits` in SoundService with Sounds named after the set (several Sounds of one name are takes picked among; the SoundGroup of the first is used).
- **A wince**: the one struck shows the `Pain` expression for a moment (stronger and longer the harder the blow), and the attacker's face sets (`Determined`, lightly) while it throws a blow. This needs a FaceControls in the character, as Character Studio characters have; the expressions sit at priority 5, over a script's at the default 0.
- **The camera**: in first person, the body camera of the one struck snaps with the blow and settles, and the attacker's gives a little as its blow lands. It is part of the controller's `BodyCamera` motion, so the player's Camera motion setting turns it down or off with the rest.
- **The body giving way** is the reaction's: the ragdoll's flinch at the bone struck, then the reaction clip and the stagger (above).

Attacks and reactions play as AnimationTracks over the state machine (each one an `Animation` the Fighter adds to the Animator, named after its clip), so a project's own clips work: give the state machine states with the names above, or a state machine whose states play your clips.

## Players on their own devices

In a game with a server (hand combat C5, part 1), a joined player's keys ask the server, which plays every Fighter's attacks and judges every blow, as for an NPC:

- **Where they saw it.** A joined player sees the others where they were half a round trip and the smoothing delay ago, the same lag that a gun's shots are compensated for. Their blows are swept against the others' bodies moved back to where those characters' root parts were when the attacker's device showed them, and their lunge goes where they saw the target. Over 100 ms each way, a jab at someone walking past lands as it looked to the attacker; without this it whiffs.
- **The movement goes to the device that moves the character.** With `Players.CharacterAuthority` "Client" (the default), each player's device moves their own character, so what a fight does to it (slower and turning less while attacking or blocking, the lunge, a stagger's or knockdown's push, the body camera's jolt) is sent from the server to that device, which gives it to its own controller (`FighterOrder`, reliable). While a joined player's lunge plays, the server throws their blow from where the lunge has them, since their own updates reach it a round trip later. A knocked-down joined player's device says when they meet the ground (`FighterLanded`), and the server plays the thud for everyone. A lunge or a knockback moves a character faster than it walks, so the server's movement check lets it for as long as it lasts and a second after (Shield's `AllowMovement`, which notes each in the player's evidence at Info).
- **Your own attack starts at once** (part 2, `gameplay/src/combat_system/predict.rs`). A joined player's device keeps its own copy of their Fighter's rules, fed the same presses it sends, and plays the attack's clip (and a combo's next) on a track of its own the frame they click. When the server's track for that attack arrives, the device hands over to it where its own had got to, so the swing carries on without a restart or a second swing over it; from then on the server's track decides (hit stop, the recovery, being cut short by a blow). If the server doesn't start the attack within a second (the fighter was hit first, or swimming), the device's own fades out. While the server has the fighter stunned or blocking, presses aren't guessed at. The device also sets its own fight clips' `LowerBodyWeight` from the player's own keys, so a jab on the move keeps the legs walking on their screen.
- The others' attacks, the reactions and the faces are the server's AnimationTracks and expressions, which replicate as usual.

## Limits now

- Jumping and sliding attacks, and finishers, aren't made yet.
- The sword's blade is a capsule along the forearm, as long as the Tool's longest side.
- In a game with a server, only the attack's clip is played at once on the attacker's device: its slowing, turn limit and lunge, the block's guard clip and the face come with the server's word a round trip later. `Hit`, `Blocked` and `Parried` fire on the server and, in a game on one device, its ClientScripts.
- `LowerBodyWeight` isn't replicated: other players see a joined player's walking jab with the clip's own footwork.
