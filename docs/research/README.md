# Research reports

The audits, plans and research behind the engine's features, one file or folder per brief. They are records: code and topic files cite them as the reason for a design, so they stay where they are when the work is done. What the engine does now is in the topic files ([docs/README.md](../README.md)); a report is the history of how it got there.

Each row says when the report was written and what it is. **Superseded** means a later report replaced it; read that one instead.

## Engine-wide audits and roadmaps

| Report | Date | What it is |
|---|---|---|
| [engine-modernization-report.md](engine-modernization-report.md) and [engine-modernization/](engine-modernization/) | 2026-11-10 | Architecture audit against Unreal, Godot, Unity and Roblox Studio; the roadmap item IDs I*, M*, L* |
| [usability/](usability/) | 2026-11-10 | Editor usability audit (U1-U20), the design system audit, the block editor pass and the refactoring audit |
| [engine-comparison.md](engine-comparison.md) | 2026-11-11 | Snapshot of Axcenity against Unity, Unreal, Roblox Studio, Godot and s&box |
| [engine-gap-analysis.md](engine-gap-analysis.md) | 2026-11-11 | Gap analysis, items G1-G16; its status moved to the competitive roadmap |
| [competitive-development-roadmap.md](competitive-development-roadmap.md) | 2026-11-12 | The competitive roadmap, items R* (sections 2 and 12 track status) |
| [cohesion-pass.md](cohesion-pass.md) | 2026-11-12 | Editor cohesion audit and plan, CP1-CP9 |
| [qa-audit/](qa-audit/) | 2026-11-27 | Whole-engine QA and first-time-user audit |
| [performance-initiative/](performance-initiative/) | 2026-11-28 | Performance and scalability audit and roadmap, PI-* |
| [engineering-audit/](engineering-audit/) | 2026-12-01 | Engineering audit (EA findings), plan R21-R29. The earlier audit of 2026-11-22 (REM items) is [docs/engineering/](../engineering/) |
| [feature-expansion/](feature-expansion/) | 2026-12-02 | The AE program, AE-01 to AE-18 |
| [roblox-parity.md](roblox-parity.md) | 2026-12-06 | Where Axcenity stands against Roblox in sixteen areas, RP-* |
| [roblox-parity-multiplayer-runs.md](roblox-parity-multiplayer-runs.md) | 2026-12-06 | Multiplayer runs across several computers (RP-01) |

## Rendering and lighting

| Report | Date | What it is |
|---|---|---|
| [hardware-ray-tracing.md](hardware-ray-tracing.md) | 2026-11-12 | Optional hardware ray tracing: research and phases RT0-RT* |
| [lighting-engine-audit.md](lighting-engine-audit.md) | 2026-11-13 | Lighting engine audit, LE1-LE7 |
| [runtime-lighting-parity.md](runtime-lighting-parity.md) | 2026-11-14 | Ray traced lighting in played games, RL0-RL5 |
| [global-illumination.md](global-illumination.md) | 2026-11-13 | Global illumination options and stages (R18) |
| [aaa-rendering-techniques.md](aaa-rendering-techniques.md) | 2026-11-27 | Rendering techniques for Unity HDRP / Unreal 5 performance and a TLOU2 / RDR2 look |
| [foliage-grass-seasons.md](foliage-grass-seasons.md) | 2026-11-28 | Trees, terrain grass and seasons: audit and plan |
| [native-rt-virtual-geometry-gi.md](native-rt-virtual-geometry-gi.md) | 2026-12-01 | Native ray tracing, virtual geometry and GI: evaluation |
| [vfx-editor.md](vfx-editor.md) | 2026-11-12 | Visual effects editor design (R17) |
| [desert-homestead-water-2026-11.md](desert-homestead-water-2026-11.md) | 2026-11-26 | Water's frame cost on Desert Homestead (measurements) |

## Characters and animation

| Report | Date | What it is |
|---|---|---|
| [default-humanoid.md](default-humanoid.md) | 2026-11-14 | The default humanoid's specification. Its art and asset were superseded twice (see its top) |
| [character-studio.md](character-studio.md) | 2026-11-14 | **Superseded** the same day by the Character Studio overhaul plan (`plans/axcenity-engine-character-studio.md`, records in [../development/character-studio/](../development/character-studio/)) |
| [facial-animation.md](facial-animation.md) | 2026-11-14 | Facial animation specification and plan F0-F7 |
| [animation-production.md](animation-production.md) | 2026-11-14 | Animation production, AP1-AP7 (the animation AP, not the physics AP) |
| [motion-matching.md](motion-matching.md) | 2026-11-14 | Motion matching (AP7 of animation production) |
| [character-clothing-workflow.md](character-clothing-workflow.md) | 2026-11-24 | Clothing that conforms to a morphable body: workflow research |

## Scripting, editor and tools

| Report | Date | What it is |
|---|---|---|
| [native-vector-check.md](native-vector-check.md) | 2026-11-10 | Whether Vector3 can be Luau's native `vector`: not yet |
| [scripts-in-objects.md](scripts-in-objects.md) | 2026-11-11 | Scripts inside objects (G2): design |
| [asset-sources/](asset-sources/) | 2026-11-11 | The Axcenity Toolbox: assessment, architecture and plan |
| [mcp/](mcp/) | 2026-11-11 | The editor's MCP toolkit |
| [model-studio-r15.md](model-studio-r15.md) | 2026-11-13 | Model Studio improvements (R15) |
| [import-formats-and-plugins.md](import-formats-and-plugins.md) | 2026-11-14 | USD, Alembic and OBJ import, import presets, the plugin API (P7) |
| [scripting-coverage.md](scripting-coverage.md) | 2026-11-30 | What the editor controls that scripts couldn't, SC1-SC6 |
| [naming.md](naming.md) | 2026-12-01 | Axcenity's own names for the editor and the script API |

## Worlds

| Report | Date | What it is |
|---|---|---|
| [world-regions-r16.md](world-regions-r16.md) | 2026-11-13 | Large worlds: regions and data layers (R16) |
| [procedural-worlds.md](procedural-worlds.md) | 2026-11-14 | Procedural world creation, PW* |
| [advanced-physics/](advanced-physics/) | 2026-12-02 | The advanced physics program AP0-AP9 (water, destruction, vehicles, ropes, cloth, ragdolls) |

## Multiplayer, collaboration and online

| Report | Date | What it is |
|---|---|---|
| [release-system/](release-system/) | 2026-11-11 | Versioning, releases, updates and the Version Explorer |
| [team-create.md](team-create.md) | 2026-11-11 | Team Create's architecture (TC1-TC7). **Followed by** Collaborate |
| [collaborate.md](collaborate.md) | 2026-11-12 | Collaborate: the Team Create audit and plan C1-C12 |
| [collaborate-persistent.md](collaborate-persistent.md) | 2026-11-12 | Collaborate 2.0: persistent projects, Git sync, host handoff |
| [collaborate-accounts.md](collaborate-accounts.md) | 2026-11-12 | Collaborate accounts through a website (C12): design only |
| [teamwork.md](teamwork.md) | 2026-11-12 | The shared board: tasks, bugs, goals and history |
| [online-services.md](online-services.md) | 2026-11-13 | Axcenity Online services (R19): design only |
| [multiplayer-readiness.md](multiplayer-readiness.md) | 2026-11-14 | Multiplayer ready for public hosting, MP0-MP6 |
| [player-hosted-multiplayer.md](player-hosted-multiplayer.md) | 2026-11-30 | Player-hosted multiplayer and Steam, SH0-SH5 |
| [shield.md](shield.md) | 2026-12-01 | Axcenity Shield: audit and security design (Phase 0) |

## Platforms

| Report | Date | What it is |
|---|---|---|
| [platform-expansion.md](platform-expansion.md) | 2026-11-13 | Platform research (R20). **Superseded** for Android, iOS and VR by the cross-platform expansion |
| [cross-platform-expansion/](cross-platform-expansion/) | 2026-11-30 | Android, iOS, iPadOS and VR from one codebase, AXP* |
| [xr/](xr/) | 2026-12-07 | Axcenity XR: VR and motion capture through OpenXR |
| [vr-play/](vr-play/) | 2026-12-08 | Games played in a VR headset, VR1-VR9 |
