# Hand combat

Paul's ask of 2026-12-25: hand combat and attacks that feel as fluid as the movement, built on the engine's own movement and animation. Movement (states, vault, slide, the controller) is the movement thread's; reacting to the surroundings (feet, hands, head, the living face) is the surroundings thread's. This file is the combat part: what other games do, what the engine already had, the design, and the stages.

## What strong melee games do

- **Phases with frame data.** An attack has a wind-up (startup), a window it can hit in (active frames) and a recovery. Fighting games and action games time everything against these ([frame data](https://dev.to/wtschmidt/frame-data-in-fighting-games-40ie)).
- **Buffered presses and cancel windows.** A press made a little early is stored and played as soon as the attack may be cancelled; a later press replaces it. God of War lets most basic attacks cancel before the hit, its specials only after it; Ninja Gaiden allows nothing before the hit frame ([Combat Canceled](https://www.gamedeveloper.com/game-platforms/combat-canceled-i-god-of-war-i-action-game-design)). Cancel design decides whether combat feels crisp or laggy.
- **Hit stop.** Both fighters freeze for a few hundredths of a second when a blow lands, longer for a heavy one: it is what makes a hit feel solid ([impact freeze](https://sonichurricane.com/?p=1043)).
- **Start conditions, tracking and invulnerable frames on the timeline.** The Last of Us Part II's melee attacks have range, facing and line-of-motion conditions to start, and timeline tags for hit frames, target tracking and invulnerability ([Naughty Dog's melee](https://gamedeveloper.com/design/how-naughty-dog-defined-melee-attacks-and-behaviors-in-i-the-last-of-us-part-ii-i-)).
- **Warping toward the target.** Unreal's Motion Warping bends an attack's root motion inside a named window so the character ends at (or facing) a target ([Motion Warping](https://dev.epicgames.com/documentation/en-us/unreal-engine/motion-warping-in-unreal-engine)); Arkham's free-flow combat picks the enemy the stick points at and closes the gap with the attack ([Arkham combat](https://gamedesignskills.com/game-design/batman-arkham-combat/)).
- **Reactions by weight and direction.** A light blow is a flinch that doesn't stop the fight, a medium one a hit reaction and stagger, a heavy one a knock back, the heaviest a knockdown.

## What the engine already had

- Starter clips (Quaternius's Universal Animation Library, CC0, in `HumanoidAnimations.glb`), each a state of the default state machine: `PunchJab`, `PunchCross`, `Hook`/`HookRecover`, `SwordSlashA/B/C` with recovers, `SwordCombo`, `SwordHeavyCombo`, `SwordBlock`, `ShieldBash`, `HitReact`, `HitHead`, `Knockback`, `Death`, `GetUp`, `Roll`. No Mixamo.
- Animator layers with bone masks and `SetLayerWeight`, clip events (`AnimationEvent`), inertial transitions (MM1).
- `BodyCapsules` (sixteen capsules fitted to the skin, posed each frame), the ragdoll on the anatomy table, `Ragdoll:Hit` (a flinch while the ragdoll is off, `anim/hit_reaction.rs`), powered ragdolls (`Strength`), `GetUpState`/`GetUpFaceDownState`.
- `Health:TakeDamage(amount, source)`, factions, Tools with a hold clip, Shield's lag-compensated hit claims for guns.
- Missing: anything that times an attack, finds what it hits, chains attacks, blocks, parries, or picks a reaction.

## Design

- **Strike paths** (`anim/src/strike.rs`). An attack's clip is played once on the character's skeleton (60 frames a second) and the capsules of the parts it strikes with are kept in the model's space. The window it can hit in comes from the clip's `HitStart`/`HitEnd` events, or else from the motion: the frames around the leading part's fastest move *away from the chest* (a punch's extension, a slash's arc, not the wind-up or the pull back). Baking needs only the model and the clip, so a dedicated server that poses nothing can judge hits. Contacts are swept capsule against capsule, so a fast fist can't pass through a thin arm between frames.
- **Rules** (`gameplay/src/combat.rs`, pure). A `Fighter` holds a `Moveset` and goes Ready → Attacking (wind-up, window, recovery) → Ready, or Blocking, or Stunned. Presses are buffered for 0.3 s; a follow-up starts only from the end of the window (after the blow), and a block can cut recovery short. Hit stop freezes the fighter's clock. `resolve` judges a contact: invulnerable (a dodge's frames) misses; a block covering the blow's direction (70° each side) stops it, unless the attack is unblockable; a block raised within 0.18 s parries and the attacker recoils; heavy blows break a guard (a quarter of the damage). Reactions by weight: Light (flinch), Medium (hit reaction, stagger), Heavy (knock back), Knockdown (ragdoll). `pick_target` is a soft lock (near and ahead), `lunge_to` where a lunge ends (reach short of the target, capped).
- **Built-in movesets**: unarmed (Jab → Cross → Hook, heavy Charge that knocks down) and sword (SlashA → B → C, heavy combo).
- **Shared with movement** (agreed with the movement thread): combat reads `Controllers::movement(id)` (`MoveFrame`: kind, phase, velocity, grounded) to refuse attacks mid-vault and to pick a sliding or jumping attack; it writes `Controllers::set_request(id, MoveRequest { speed_scale, turn_limit, warp })` for lunges and slowed turning while attacking, and calls `Controllers::interrupt(id, Interrupt { kind: Stagger | Down, seconds, push })` when a blow staggers or knocks down. Movement owns the roll; combat reads its phase for invulnerable frames.
- **Shared with the surroundings thread**: combat sets the controller's `LookTarget` to the opponent, so the head and eyes track it, and publishes `AnimatorState::combat_weight` (0 to 1) so hand placement and leaning fade out during attacks and reactions while the feet stay planted.

## Stages

1. **C1 strike paths and rules** (PR 1769): `anim::strike`, `gameplay::combat`, tests on the starter clips.
2. **C2 the Fighter** (built: `gameplay/src/combat_system.rs`, [../scripting/api-combat.md](../scripting/api-combat.md)): a `Fighter` Instance in a character (moveset, player control: Primary for a light attack, held for heavy, the Block action (F, left trigger) to block, since the right mouse button turns the camera), the server's step (bake paths per model and clip, sweep strikes against other characters' body capsules, or their root part on a host that poses nothing), damage through Health, hit stop on both Animators, reactions (flinch through the Ragdoll, `HitReact`/`HitHead` states, `Knockback`, the ragdoll for knockdowns with `GetUp`), events (`Hit`, `Blocked`, `Parried`), a sample project.
3. **C3 with movement**: lunges and turning through `MoveRequest`, staggers and knockdowns through `interrupt`, the roll's invulnerable frames, `LookTarget` and `combat_weight` came with C2; left: sliding and jumping attacks.
4. **C4 feel**: an upper-body layer so light attacks play over walking, camera shake and sounds on impact, hit sparks, the blocked-blow clip (`SwordBlock`), finishing moves on a downed fighter.
5. **C5 multiplayer**: a joined player's presses through `system::send_request`, the attack played at once on their own device (predicted), hits judged on the server with Shield's rewind.

## Limits

- The starter library has front hit reactions only; side and back blows read through the physical flinch (which turns the body the way it's struck) rather than their own clips.
- Its clips are snappy (a fist peaks at 10–16 m/s), so found windows are short (two to five frames at 60 a second); swept contacts cover the motion between frames.
