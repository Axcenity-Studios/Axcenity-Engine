---
description: "The service with what each player starts with: PlayerScripts, and the StarterCharacter each character is a copy of."
---

# PlayerSetup

```luau
game.PlayerSetup
```

The service with what each player starts with: PlayerScripts, and the StarterCharacter each character is a copy of.

It also has every member of [Instance](Instance.md).

### Properties

#### StarterCharacter

```luau
PlayerSetup.StarterCharacter: string
```

The prefab (`assets/prefabs/*.prefab.json`) each player's character is a copy of. Empty uses the character Insert > Character makes: six welded parts with an Avatar, a ThirdPersonController, a Health, an Inventory and an Animator.

#### CharacterFootPlacement

```luau
PlayerSetup.CharacterFootPlacement: boolean
```

If true, each player's character spawns with its controller's FootPlacement on. If false, a StarterCharacter prefab keeps its own setting.

#### CharacterReactions

```luau
PlayerSetup.CharacterReactions: boolean
```

If true, each player's character spawns reacting to its surroundings: its controller's FootPlacement, LookAround and HandPlacement on and BodyLean at 1, and its face's Reactions at 1 (with a FaceControls added to the MeshPart its Animator is in, at Liveliness 0.7, if it has none). What a StarterCharacter prefab already turned on stays on. New projects start with it on; an older project keeps its characters as they were until it's turned on.

#### CharacterFighting

```luau
PlayerSetup.CharacterFighting: boolean
```

If true, every player can punch with left click (held for a heavy blow) and guard with F, and a knocked-out character falls. Off by default. Each player's character gets a Fighter (with FallWhenKnockedOut on) if it has none, and its controller's FootPlacement is turned on so its feet step as it moves in and out to punch; a Fighter a StarterCharacter prefab already has is left as it is.

