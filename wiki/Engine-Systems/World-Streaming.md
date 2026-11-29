---
title: World streaming
type: system
status: current
implementation: partial
crates: [core, scene, net, physics, render]
source: [crates/core/src/streaming.rs, crates/scene/src/streaming.rs, crates/net/src/streaming.rs, crates/render/src/renderer/uploads.rs]
docs: [docs/architecture/streaming.md]
verified: 2026-11-29
verified_commit: 809ba37
tags: [system/streaming, large-worlds]
---

# World streaming

> [!summary]
> Phase 80: on a world too big to keep whole, each device has only what's near it. **Off by default** (`Workspace.StreamingEnabled`); with it off nothing here runs and projects play exactly as before. `core::streaming::Partition` splits the Workspace into **units** that load together (a loose part, a Model without nested Models, an `Atomic` Model); the server sends each joined player their share; a host's own screen leaves out of range content, frees its GPU copies, makes terrain chunks' weights on a thread and lets far physics sleep. **Partial**: built and tested, one plan criterion still open, not on by default.

## Architecture

```mermaid
flowchart LR
  P["core::streaming::Partition<br/>(follows the Workspace's moves log;<br/>split again only when it can't)"] --> NS["net::streaming Streams<br/>per player: MinRadius now, out to TargetRadius<br/>nearest first, 4,000 Instances/s,<br/>at most 1,000 sent a frame, 4,000 for all;<br/>each player's tick in its own turn"]
  P --> SS["scene::Streaming (host's screen)<br/>in range of the camera"]
  SS --> DL[build_draw_list leaves the rest out]
  SS --> GPU["GPU keeps what fits its memory budgets (ADR-0051);<br/>background uploads for what is not there"]
  SS --> TC[terrain chunk weights made on a worker]
  SS --> PH[Physics::set_far_sleep]
  P --> OV["editor Streaming overlay (R16)<br/>unit boxes by Reach, legend from<br/>Partition::summary"]
```

## Settings

`StreamingMinRadius` (64), `StreamingTargetRadius` (1024), unload 25% past the target; `Model.ModelStreamingMode` `Default`/`Atomic`/`Persistent`. Characters, LocalScript holders and Persistent Models always stay.

## Performance

**Measured** (`bench_50000_parts_streaming`, RX 9070 XT, release): 50,000 parts over 4 km: 6.2 ms physics, 0.7 ms streaming, against a 16.7 ms budget (`docs/architecture/streaming.md`).

**Measured** (streaming world, `axcenity-test --make-streaming`, Container, release, `--bench 600`): the server with one joined player went from 21.9 to 4.2 ms a frame, Network send 16.7 → 2.0 ms, after ownership, replication and the partition stopped reading every part every frame. **Measured** (PI-7, same world, `--bench 1800`, a teleport every 5 s): the worst server frame went from 42.0 to 14.5 ms, Network send's worst 40.3 → 12.6 ms, and the 0.1% low from 31.6 to 79.9 fps, after the partition stopped splitting the world again for a ForceField going (35 ms) and a teleport's 2,700 Instances went over three frames. A teleport's tick still costs about 8 ms (going over the player's units and the first 1,000 creates). The desktop numbers that tick the plan's criterion are still to be taken ([Optimization log](../Performance/Optimization-Log.md)).

**Measured** (PI-12, streaming world, `--bench-clients 64 --max-players 128`, Container, two alternating rounds): each player's tick in its own turn of the 0.2 s, one create budget shared by all players, and ticks that look only at units coming and going took the worst frame from 284 to 65 ms and the 1% low from 4.8 to 18.3 fps, with the median inside the container's noise ([Optimization log](../Performance/Optimization-Log.md)).

## Limitations

- A flat Model with thousands of loose parts is one unit; big maps must be nested in Models or Folders to stream. The editor's Streaming overlay names a unit of more than 1,000 Instances.
- A texture draws white until its background upload finishes.
- Editing draws everything unless Stream While Editing (R16.3) is on: then it streams around the camera as Play does, keeping the selection drawn; a click goes through what's streamed out. The Streaming overlay (R16) shows what would stream around the camera while editing: unit boxes by reach, always-there parts, radii and counts. Data layers (R16.2, `docs/editor/layers.md`) can hide or lock a tagged set while editing, and a top-level Folder or Model can be unloaded in the editor as a region (R16.3b); in games (R16.4) `DataLayerService:SetLayerActive` parks a switched-off layer's members inside its `DataLayer`, out of the Workspace and never sent to players, and puts them back in their old places; save slots keep each layer's state.
- The partition follows the Workspace's moves log (PI-7, `core/src/streaming/patch.rs`); it still splits everything again (about 35 ms for 51,000 parts in the container) when a Folder moves, a Model stops holding Models, or more than 256 things move at once. A Model's `ModelStreamingMode` changed while playing counts once it or what it's in moves.

## Related documentation

`docs/architecture/streaming.md`; [Networking](Networking.md), [Scene bridge](Scene-Bridge.md); `crates/samples/projects/streaming`
