---
title: "ADR-0057: The repository ships only content it may redistribute"
type: adr
adr: 57
adr_status: Accepted
date: 2026-12-01
supersedes:
superseded_by:
affects: [samples, mesh_edit, editor, anim, assets]
source: [crates/samples/projects, crates/mesh_edit/src/rig/template.rs, assets/characters/human/sample_walker.py]
docs: [docs/project/samples.md, docs/editor/model-studio.md]
tags: [adr, assets, licensing, samples, animation]
---

# ADR-0057: The repository ships only content it may redistribute

- **Status:** Accepted (Paul, 2026-12-01: he read a character service's terms, which forbid shipping its animations and characters on their own, and asked for everything from it to leave the repository; he chose to keep generic bone-name matching and to purge the files from git history after the change merges)
- **Date:** 2026-12-01
- **Affected systems:** the sample projects, the Model Studio's Humanoid template, the tests that loaded the downloaded character, the importer's take naming, retargeting's bone names

## Context and problem

The `character` and `events` samples held a character and its walk and run downloaded from an online character service (two copies of a 28 MB FBX and their textures), and the Model Studio's Humanoid template copied that character's skeleton (its bone names and rest offsets), which was compiled into every editor. The repository is public, so it redistributed those files on their own, which the service's terms don't allow. About twenty tests loaded the character.

## Considered alternatives

| Option | For | Against |
|---|---|---|
| Keep the files, ship nothing in releases | No work | The public repository still hands them out |
| **Replace them with the engine's own default humanoid ([ADR-0050](ADR-0050-The-Engine-Ships-One-Character-Family-MakeHumans-Body-With-Quaterniuss-Animations.md)) and rebuild the template on its skeleton** | Everything left is CC0 or the engine's own; the template's clips are the starter animations every project has | Tests and samples move to another character; the template's bone names change |
| Also drop bone-name rules that recognise that service's naming | Nothing in the code refers to it | A user's own downloads need a hand-made bone map |

## Decision

- Samples and tests use only the engine's own content: the default humanoid (`assets/characters/human/Humanoid.glb` and `HumanoidAnimations.glb`, MakeHuman CC0 and Quaternius CC0), the Noodle, and generated files (`events`' `Walking.glb` from `sample_walker.py`, `pbr`'s `embedded_pyramid.fbx` from the assets tests).
- The Humanoid template is the default humanoid's skeleton (`Root`, `Hips` … `RightToes`, metres) with a `HeadTop` tip, so the starter animations play on a rigged model without retargeting.
- Users' own downloads keep working: names are matched by generic rules (any `namespace:` and a first word ending in `rig` are dropped), with no service named in code, docs or the editor.
- The removed files are purged from git history after the change merges (Paul's choice).

## Consequences

- A Model Studio model rigged before 2026-12-01 keeps its old bone names; the starter animations play on it through retargeting, not by name.
- `docs/project/samples.md` says a sample holds only content the engine may ship.
