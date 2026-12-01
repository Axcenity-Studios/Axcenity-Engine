---
title: Navigation and AI
type: system
status: current
implementation: implemented
crates: [nav]
source: [crates/nav/src/lib.rs, crates/nav/src/builder.rs, crates/nav/src/shared.rs, crates/nav/src/path.rs, crates/nav/src/agents.rs, crates/nav/src/perception.rs, crates/nav/src/behavior.rs]
docs: [docs/architecture/navigation.md, crates/nav/CLAUDE.md]
verified: 2026-12-01
verified_commit: 3292d1d
tags: [system/nav, ai]
---

# Navigation and AI

> [!summary]
> `nav` builds **one navigation mesh per game** from the ground colliders physics would simulate (anchored parts, welded-to-anchored parts, terrain, colliding foliage), finds paths across it, steps `NavigationAgent`s with local avoidance, gives them sight and hearing of every player's character, and runs `.behaviortree.json` behavior trees. The mesh is a grid of column cells (default 1 unit) with slope, headroom and step rules matching the character controllers. Agents and Humanoids' `MoveTo` share it (`SharedNavMesh`), and rebuilds are assembled on a `navmesh build` worker (M13). **Implemented.**

## Architecture

```mermaid
flowchart LR
  W[(World)] -->|"MeshBuilder::look<br/>(game thread: re-read changed ground parts)"| B[pieces per part]
  B -->|"Assembly::run<br/>(navmesh build thread)"| M[NavMesh: cells, links, regions]
  M -->|"applied ~0.1 s later"| S[SharedNavMesh]
  S --> AG[Agents::step: paths, steering, perception, behavior trees]
  S --> HU["script::humanoid MoveTo"]
  S --> PS["gameplay PathService: scripts' Path, Blocked"]
```

- Building **reads** the world and never writes. Unanchored parts are not ground (I7), so moving crates don't trigger rebuilds; agents walk through where they lie.
- Refresh: after 0.5 s of game time since a look that found a change, re-read changed parts; if the mesh must change, a worker assembles it while agents walk on the old one.

## Integration

Frame steps `agents.step` and `agents.sensed` (Input stage); hosts fire `PlayerSensed(sense, player)` with the Player whose character it is (EA05-02). Scripts plan their own routes with `game:GetService("PathService")` (`gameplay/src/path_service.rs`, EA05-09): `CreatePath`, `path:Compute(from, to)`, `GetWaypoints`, `Status`/`Reason`, and `Blocked`/`Unblocked` checked after each rebuild (so at most ~0.6 s after an anchored part moves). Agents write only their own body and `Destination`, `Status`, `SeesPlayer`, `HearsPlayer`, plus the attributes their tree's **Set Attribute** names. Trees read attributes with **Attribute Is?**, so scripts and trees talk through the agent's attributes; **Inverter**, **Cooldown** and **Repeat** decorate one child (EA05-10).

## Dependencies

`core`, `assets`, `physics` (`part_solids`), `character` (to leave character bodies out). `physics` and `character` must never depend on `nav`.

## Performance

**Measured** (details: [Optimization log](../Performance/Optimization-Log.md)):

| Change | Result |
|---|---|
| I7 anchored ground only, incremental `MeshBuilder` (cloud, S10k) | Agents median 4.2–4.6 → 0.36–0.38 ms; worst 120–137 → 26–29 ms (test runner) |
| M13 build on a worker, one shared mesh | Agents worst 25–36 → 4.0–5.6 ms; mean 0.89–1.07 → 0.33–0.38 ms |
| Reference | A 512-unit terrain at 1-unit cells builds in about 50 ms; S10k from scratch about 110 ms (cloud) |
| What's left | The worst frame is `MeshBuilder::look` re-reading 100 turning spinners (2.9–3.9 ms); Callgrind put the navmesh refresh at 19% of S10k frame instructions (PR #59) |

## Testing

`src/tests.rs` (mesh), `shared_tests.rs` (worker, sharing), `agent_tests.rs`, `perception_tests.rs`, `behavior_tests.rs`.

## Development guidance

- Keep `part_key` (`SHAPE_PROPERTIES`) in step with `physics::part_solids`, or meshes won't rebuild after a change.
- `BEHAVIOR_NODE_KINDS` must match `blocks::behavior_tree::BEHAVIOR_NODES`.

## Related documentation

`docs/architecture/navigation.md`; [Characters](Characters.md), [Physics](Physics.md), [Blocks and graphs](Blocks-and-Graphs.md)
