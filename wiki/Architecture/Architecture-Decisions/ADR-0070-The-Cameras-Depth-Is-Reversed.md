---
title: "ADR-0070: The camera's depth is reversed (1 near, 0 far)"
type: adr
adr: 70
adr_status: Proposed
date: 2026-12-25
supersedes:
superseded_by:
affects: [render]
source: [crates/render/src/renderer/types.rs, crates/render/src/renderer/lighting.rs, crates/render/src/depth_start.wgsl, crates/render/src/depth_pyramid.wgsl, crates/render/src/cluster_culling.wgsl, crates/render/src/fsr3.wgsl, crates/render/src/temporal.wgsl]
docs: [docs/rendering/pipeline.md]
tags: [adr, rendering]
---

# ADR-0070: The camera's depth is reversed (1 near, 0 far)

- **Status:** Proposed (the coordinator's call, 2026-12-25, after the road assets' signs flickered far off; Paul has raised distant flicker again and again).
- **Date:** 2026-12-25
- **Affected systems:** Render (every camera pass: the projection, depth tests and clears, and every shader that reads the camera's depth).

## Context and problem

The camera drew into `Depth32Float` the usual way round: 0 at the near plane (0.1 units), 1 at the far plane (5000), tested with `Less`. A perspective projection spends almost all of depth's range close to the camera, and a float's steps are coarsest near 1, where all of the far view lands. A step was about 6e-7 × distance² units: 17 mm at 100 m and 68 mm at 200 m. Two surfaces closer together than that (a road sign's face 4 mm over its backing, a painted line, a decal on a wall far off) flickered through each other as the camera moved.

## Decision

The camera's projection keeps its X, Y and W and has its depth reversed: 1 at the near plane, 0 at the far plane (`lighting::reversed_depth`, applied in `view_matrices`, so the headset's angled eyes and every probe or bake that draws through the scene's pipelines are reversed too). The camera's depth is cleared to 0 (`DEPTH_CLEAR`) and tested with `Greater` and `GreaterEqual` (`NEARER`, `NEARER_OR_SAME`). The float's fine end now meets the distance's coarse one: a step is about 1.2e-7 × distance, about 0.01 mm at 100 m. The format, its memory and its cost are unchanged; the far plane stays at 5000.

Shadow maps keep their depth the usual way round: their own projections (orthographic cascades, spot and point lights), `Less`, cleared to 1. Only the camera's depth changes.

Everything that reads the camera's depth follows: the sky is depth 0 (a dozen shaders' "nothing drawn here" tests), the depth pyramid keeps the least depth (virtual geometry's occlusion culling tests a cluster's nearest depth against it), the depth start writes one float down, TAA's and FSR3's nearest-in-3×3 take the greatest depth, FSR3, TAA and screen-space reflections turn depth into distance by the reversed formula, the decal, terrain-blend and grid biases push toward the camera with a greater depth, rays through the screen are taken to its far plane (depth 0), and the occlusion probe and the headset's panel compare the reversed way. Shaders that rebuild a position through the inverse matrix need nothing.

## Consequences

- A surface a few millimetres over another stops fighting with it at any distance in view (`renderer/tests/far_depth.rs`: 4 mm apart at 100 m and 200 m).
- A depth value is not 0-near any more: new code that reads the camera's depth must take 0 as the sky and nearer as greater (`DEPTH_CLEAR`'s doc says so). A shadow map's depth is still the other way round.
- An infinite far plane would come free (depth n/z) but isn't taken: the far plane's distance is read in several places.
